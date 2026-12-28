#include "soundengine.h"

#include <QFile>
#include <QMetaObject>
#include <pulse/pulseaudio.h>
#include <pulse/simple.h>
#include <algorithm>
#include <chrono>
#include <cmath>
#include <cstring>

namespace
{
constexpr uint32_t kMixRate = 44100;
constexpr size_t kChunkFrames = 256; // ~5.8ms latency
constexpr size_t kMaxVoices = 8;
} // namespace

SoundEngine::SoundEngine(QObject *parent)
    : QObject(parent)
{
    m_clock.start();
    loadAllWavs();
    m_audioThread = std::thread(&SoundEngine::audioWorkerLoop, this);
    startVolumeWatcher();
}

SoundEngine::~SoundEngine()
{
    stopVolumeWatcher();
    {
        std::lock_guard<std::mutex> lk(m_mixMutex);
        m_stopping = true;
    }
    m_mixCv.notify_all();
    if (m_audioThread.joinable()) {
        m_audioThread.join();
    }
}

void SoundEngine::loadAllWavs()
{
    const QStringList names = {
        QStringLiteral("tap"),
        QStringLiteral("tap2"),
        QStringLiteral("roll"),
        QStringLiteral("purr"),
        QStringLiteral("fall"),
        QStringLiteral("voice-cat"),
        QStringLiteral("voice-fox"),
        QStringLiteral("voice-bunny"),
        QStringLiteral("voice-bear"),
        QStringLiteral("voice-dog"),
        QStringLiteral("voice-picture"),
    };
    for (const QString &n : names) {
        QFile f(QStringLiteral(":/sounds/") + n + QStringLiteral(".wav"));
        if (!f.open(QIODevice::ReadOnly)) continue;
        WavSample s;
        if (parseWavTo44kMono(f.readAll(), s)) {
            m_samples.insert(n, std::move(s));
        }
    }
}

bool SoundEngine::parseWavTo44kMono(const QByteArray &data, WavSample &out) const
{
    if (data.size() < 44) return false;
    const auto *b = reinterpret_cast<const uint8_t *>(data.constData());
    if (std::memcmp(b, "RIFF", 4) != 0 || std::memcmp(b + 8, "WAVE", 4) != 0) return false;

    auto u16 = [&](int off) -> uint16_t { return uint16_t(b[off]) | (uint16_t(b[off + 1]) << 8); };
    auto u32 = [&](int off) -> uint32_t {
        return uint32_t(b[off]) | (uint32_t(b[off + 1]) << 8)
            | (uint32_t(b[off + 2]) << 16) | (uint32_t(b[off + 3]) << 24);
    };

    int pos = 12;
    uint16_t audioFmt = 0, channels = 1, bitsPerSample = 0;
    uint32_t sampleRate = kMixRate;
    bool gotFmt = false;
    std::vector<int16_t> raw;

    while (pos + 8 <= data.size()) {
        const uint32_t chunkSize = u32(pos + 4);
        const int body = pos + 8;
        if (body + static_cast<int>(chunkSize) > data.size()) break;

        if (std::memcmp(b + pos, "fmt ", 4) == 0 && chunkSize >= 16) {
            audioFmt = u16(body);
            channels = std::max<uint16_t>(1, u16(body + 2));
            sampleRate = std::max<uint32_t>(8000, u32(body + 4));
            bitsPerSample = u16(body + 14);
            gotFmt = true;
        } else if (std::memcmp(b + pos, "data", 4) == 0 && gotFmt && audioFmt == 1 && bitsPerSample == 16) {
            const size_t count = chunkSize / 2;
            raw.resize(count);
            std::memcpy(raw.data(), b + body, count * 2);
            break;
        }
        pos = body + static_cast<int>(chunkSize) + (chunkSize & 1);
    }
    if (raw.empty()) return false;

    // Downmix to mono
    const size_t frames = raw.size() / channels;
    std::vector<int16_t> mono(frames);
    for (size_t i = 0; i < frames; ++i) {
        int32_t acc = 0;
        for (uint16_t c = 0; c < channels; ++c) acc += raw[i * channels + c];
        mono[i] = static_cast<int16_t>(acc / channels);
    }

    // Linear resample to 44100 Hz if needed
    if (sampleRate == kMixRate) {
        out.pcm = std::move(mono);
    } else {
        const size_t dstFrames = std::max<size_t>(1, static_cast<size_t>(std::llround(static_cast<double>(frames) * kMixRate / sampleRate)));
        out.pcm.resize(dstFrames);
        const double ratio = static_cast<double>(sampleRate) / static_cast<double>(kMixRate);
        for (size_t i = 0; i < dstFrames; ++i) {
            const double src = i * ratio;
            const size_t idx = std::min(frames - 1, static_cast<size_t>(src));
            const size_t idx2 = std::min(frames - 1, idx + 1);
            const double frac = src - static_cast<double>(idx);
            out.pcm[i] = static_cast<int16_t>(std::round(mono[idx] * (1.0 - frac) + mono[idx2] * frac));
        }
    }
    return !out.pcm.empty();
}

void SoundEngine::playCue(int actId, int animalId)
{
    QString name;
    switch (actId) {
    case 7: // LeftPaw
    case 9: // BothPaws
        name = QStringLiteral("tap");
        break;
    case 8: // RightPaw
        name = QStringLiteral("tap2");
        break;
    case 15: // Roll
        name = QStringLiteral("roll");
        break;
    case 12: // Purr
        name = QStringLiteral("purr");
        break;
    case 11: // Fall
        name = QStringLiteral("fall");
        break;
    case 14: { // Meow
        static const char *voices[] = {
            "voice-cat", "voice-fox", "voice-bunny", "voice-bear", "voice-dog", "voice-picture"
        };
        name = QLatin1String(voices[std::clamp(animalId, 0, 5)]);
        break;
    }
    default:
        return;
    }
    playNamed(name);
}

void SoundEngine::playNamed(const QString &name)
{
    if (!m_enabled.load()) return;
    const double vol = m_volume.load();
    if (vol <= 0.005) return;

    const auto it = m_samples.constFind(name);
    if (it == m_samples.constEnd()) return;

    const qint64 now = m_clock.elapsed();
    const bool isTap = name.startsWith(QLatin1String("tap"));
    const qint64 minGap = isTap ? 40 : 350;
    if (m_lastPlayedMs.contains(name) && now - m_lastPlayedMs.value(name) < minGap) {
        return;
    }
    m_lastPlayedMs.insert(name, now);

    {
        std::lock_guard<std::mutex> lk(m_mixMutex);
        if (m_voices.size() >= kMaxVoices) {
            m_voices.erase(m_voices.begin());
        }
        m_voices.push_back(ActiveVoice{&it.value().pcm, 0, static_cast<float>(vol)});
    }
    m_mixCv.notify_one();
}

void SoundEngine::audioWorkerLoop()
{
    pa_simple *stream = nullptr;
    int16_t mixBuf[kChunkFrames];
    auto lastActive = std::chrono::steady_clock::now();

    auto openStream = [&]() -> bool {
        if (stream) return true;
        pa_sample_spec ss{};
        ss.format = PA_SAMPLE_S16LE;
        ss.rate = kMixRate;
        ss.channels = 1;
        pa_buffer_attr attr{};
        attr.maxlength = static_cast<uint32_t>(-1);
        attr.tlength = static_cast<uint32_t>(kChunkFrames * sizeof(int16_t) * 2);
        attr.prebuf = static_cast<uint32_t>(-1);
        attr.minreq = static_cast<uint32_t>(-1);
        int err = 0;
        stream = pa_simple_new(nullptr, "Cat Cursor", PA_STREAM_PLAYBACK, nullptr, "sfx", &ss, nullptr, &attr, &err);
        return stream != nullptr;
    };

    auto closeStream = [&]() {
        if (!stream) return;
        int err = 0;
        pa_simple_drain(stream, &err);
        pa_simple_free(stream);
        stream = nullptr;
    };

    while (true) {
        bool hasVoices = false;
        {
            std::unique_lock<std::mutex> lk(m_mixMutex);
            if (m_voices.empty() && !m_stopping) {
                if (stream) {
                    // Wait up to 1.5s for another sound before closing the stream to save power
                    const bool woke = m_mixCv.wait_for(lk, std::chrono::milliseconds(1500), [&]() {
                        return m_stopping || !m_voices.empty();
                    });
                    if (!woke && m_voices.empty() && !m_stopping) {
                        lk.unlock();
                        closeStream();
                        continue;
                    }
                } else {
                    m_mixCv.wait(lk, [&]() { return m_stopping || !m_voices.empty(); });
                }
            }
            if (m_stopping) break;
            hasVoices = !m_voices.empty();

            if (hasVoices) {
                float accum[kChunkFrames] = {};
                for (auto it = m_voices.begin(); it != m_voices.end();) {
                    const auto &pcm = *it->pcm;
                    const size_t avail = std::min(kChunkFrames, pcm.size() - it->pos);
                    for (size_t i = 0; i < avail; ++i) {
                        accum[i] += static_cast<float>(pcm[it->pos + i]) * it->gain;
                    }
                    it->pos += avail;
                    if (it->pos >= pcm.size()) {
                        it = m_voices.erase(it);
                    } else {
                        ++it;
                    }
                }
                for (size_t i = 0; i < kChunkFrames; ++i) {
                    mixBuf[i] = static_cast<int16_t>(std::clamp(std::round(accum[i]), -32768.0f, 32767.0f));
                }
            }
        }

        if (hasVoices) {
            lastActive = std::chrono::steady_clock::now();
            if (openStream()) {
                int err = 0;
                if (pa_simple_write(stream, mixBuf, sizeof(mixBuf), &err) < 0) {
                    closeStream();
                }
            }
        }
        (void)lastActive;
    }

    closeStream();
}

// ---- PipeWire / PulseAudio system volume watcher ----

void SoundEngine::startVolumeWatcher()
{
    m_paLoop = pa_threaded_mainloop_new();
    if (!m_paLoop) return;
    pa_mainloop_api *api = pa_threaded_mainloop_get_api(m_paLoop);
    m_paCtx = pa_context_new(api, "Cat Cursor Volume Watcher");
    if (!m_paCtx) {
        pa_threaded_mainloop_free(m_paLoop);
        m_paLoop = nullptr;
        return;
    }
    pa_context_set_state_callback(m_paCtx, &SoundEngine::paContextStateCb, this);
    if (pa_context_connect(m_paCtx, nullptr, PA_CONTEXT_NOFLAGS, nullptr) < 0) {
        pa_context_unref(m_paCtx);
        pa_threaded_mainloop_free(m_paLoop);
        m_paCtx = nullptr;
        m_paLoop = nullptr;
        return;
    }
    pa_threaded_mainloop_start(m_paLoop);
}

void SoundEngine::stopVolumeWatcher()
{
    if (!m_paLoop) return;
    pa_threaded_mainloop_lock(m_paLoop);
    if (m_paCtx) {
        pa_context_set_state_callback(m_paCtx, nullptr, nullptr);
        pa_context_set_subscribe_callback(m_paCtx, nullptr, nullptr);
        pa_context_disconnect(m_paCtx);
        pa_context_unref(m_paCtx);
        m_paCtx = nullptr;
    }
    pa_threaded_mainloop_unlock(m_paLoop);
    pa_threaded_mainloop_stop(m_paLoop);
    pa_threaded_mainloop_free(m_paLoop);
    m_paLoop = nullptr;
}

void SoundEngine::handleSinkVolume(double vol)
{
    if (m_lastSysVol >= 0.0 && std::abs(vol - m_lastSysVol) > 0.004) {
        QMetaObject::invokeMethod(this, [this, vol]() {
            Q_EMIT systemVolumeChanged(vol);
        }, Qt::QueuedConnection);
    }
    m_lastSysVol = vol;
}

void SoundEngine::paContextStateCb(pa_context *c, void *userdata)
{
    auto *self = static_cast<SoundEngine *>(userdata);
    if (pa_context_get_state(c) != PA_CONTEXT_READY) return;

    auto queryDefault = [](pa_context *ctx, SoundEngine *eng) {
        pa_operation *op = pa_context_get_server_info(ctx, [](pa_context *c2, const pa_server_info *info, void *ud) {
            if (!info || !info->default_sink_name) return;
            auto *e = static_cast<SoundEngine *>(ud);
            e->m_defaultSink = QString::fromUtf8(info->default_sink_name);
            pa_operation *op2 = pa_context_get_sink_info_by_name(c2, info->default_sink_name,
                [](pa_context *, const pa_sink_info *si, int eol, void *ud2) {
                    if (eol != 0 || !si) return;
                    auto *e2 = static_cast<SoundEngine *>(ud2);
                    const double v = si->mute ? 0.0
                        : std::clamp(static_cast<double>(pa_cvolume_avg(&si->volume)) / static_cast<double>(PA_VOLUME_NORM), 0.0, 1.0);
                    e2->handleSinkVolume(v);
                }, ud);
            if (op2) pa_operation_unref(op2);
        }, eng);
        if (op) pa_operation_unref(op);
    };

    queryDefault(c, self);
    pa_context_set_subscribe_callback(c, &SoundEngine::paSubscribeCb, self);
    pa_operation *subOp = pa_context_subscribe(
        c,
        static_cast<pa_subscription_mask_t>(PA_SUBSCRIPTION_MASK_SINK | PA_SUBSCRIPTION_MASK_SERVER),
        nullptr,
        nullptr);
    if (subOp) pa_operation_unref(subOp);
}

void SoundEngine::paSubscribeCb(pa_context *c, pa_subscription_event_type_t t, uint32_t idx, void *userdata)
{
    auto *self = static_cast<SoundEngine *>(userdata);
    const int facility = t & PA_SUBSCRIPTION_EVENT_FACILITY_MASK;
    if (facility == PA_SUBSCRIPTION_EVENT_SINK) {
        pa_operation *op = pa_context_get_sink_info_by_index(c, idx,
            [](pa_context *, const pa_sink_info *si, int eol, void *ud) {
                if (eol != 0 || !si) return;
                auto *e = static_cast<SoundEngine *>(ud);
                if (!e->m_defaultSink.isEmpty() && QString::fromUtf8(si->name) != e->m_defaultSink) return;
                const double v = si->mute ? 0.0
                    : std::clamp(static_cast<double>(pa_cvolume_avg(&si->volume)) / static_cast<double>(PA_VOLUME_NORM), 0.0, 1.0);
                e->handleSinkVolume(v);
            }, self);
        if (op) pa_operation_unref(op);
    } else if (facility == PA_SUBSCRIPTION_EVENT_SERVER) {
        pa_operation *op = pa_context_get_server_info(c, [](pa_context *, const pa_server_info *info, void *ud) {
            if (!info || !info->default_sink_name) return;
            static_cast<SoundEngine *>(ud)->m_defaultSink = QString::fromUtf8(info->default_sink_name);
        }, self);
        if (op) pa_operation_unref(op);
    }
}
