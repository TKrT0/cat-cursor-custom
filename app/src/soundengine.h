#pragma once

#include <QByteArray>
#include <QElapsedTimer>
#include <QHash>
#include <QObject>
#include <QString>
#include <pulse/def.h>
#include <atomic>
#include <condition_variable>
#include <cstdint>
#include <mutex>
#include <thread>
#include <vector>

struct pa_threaded_mainloop;
struct pa_context;

struct WavSample {
    std::vector<int16_t> pcm; // Normalized to 44100 Hz mono S16LE at startup
};

class SoundEngine : public QObject
{
    Q_OBJECT
public:
    explicit SoundEngine(QObject *parent = nullptr);
    ~SoundEngine() override;

    void setEnabled(bool enabled) { m_enabled.store(enabled); }
    void setVolume(double vol) { m_volume.store(std::clamp(vol, 0.0, 1.0)); }
    bool isEnabled() const { return m_enabled.load(); }
    double volume() const { return m_volume.load(); }

    void playCue(int actId, int animalId);
    void playNamed(const QString &name);

Q_SIGNALS:
    void systemVolumeChanged(double normalizedVolume);

private:
    struct ActiveVoice {
        const std::vector<int16_t> *pcm = nullptr;
        size_t pos = 0;
        float gain = 0.5f;
    };

    void loadAllWavs();
    bool parseWavTo44kMono(const QByteArray &data, WavSample &out) const;
    void audioWorkerLoop();
    void startVolumeWatcher();
    void stopVolumeWatcher();
    void handleSinkVolume(double vol);

    QHash<QString, WavSample> m_samples;
    QHash<QString, qint64> m_lastPlayedMs;
    QElapsedTimer m_clock;
    std::atomic<bool> m_enabled{true};
    std::atomic<double> m_volume{0.5};

    // Single persistent low-latency mixer thread (sleeps with 0% CPU when idle,
    // closes PipeWire stream after 1.5s of silence so audio hardware sleeps)
    std::mutex m_mixMutex;
    std::condition_variable m_mixCv;
    std::vector<ActiveVoice> m_voices;
    bool m_stopping = false;
    std::thread m_audioThread;

    // PipeWire / PulseAudio system volume monitor
    pa_threaded_mainloop *m_paLoop = nullptr;
    pa_context *m_paCtx = nullptr;
    double m_lastSysVol = -1.0;
    QString m_defaultSink;

    static void paContextStateCb(pa_context *c, void *userdata);
    static void paSubscribeCb(pa_context *c, pa_subscription_event_type_t t, uint32_t idx, void *userdata);
};
