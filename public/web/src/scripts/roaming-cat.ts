import gsap from 'gsap';
import { ScrollTrigger } from 'gsap/ScrollTrigger';
import { ACT, WebGLCatCanvas, loadCatWasm } from './webgl-cat';

gsap.registerPlugin(ScrollTrigger);

export interface CompanionOption {
  id: string;
  label: string;
}

export const ROAMING_PETS: CompanionOption[] = [
  { id: 'marmalade', label: 'Marmalade' },
  { id: 'midnight', label: 'Midnight' },
  { id: 'voltpaw', label: 'Voltpaw' },
  { id: 'emberfox', label: 'Emberfox' },
  { id: 'frostbun', label: 'Frostbun' },
  { id: 'manitas', label: 'Manitas' },
  { id: 'roky', label: 'Roky' },
  { id: 'mise', label: 'Mise' },
];

const PARTY_POOL = [
  'voltpaw',
  'marmalade',
  'manitas',
  'emberfox',
  'frostbun',
  'midnight',
  'fox',
  'bunny',
  'frog',
  'calico',
  'tuxedo',
  'duskclaw',
  'novahound',
];

type ChapterId = 'hero' | 'features' | 'yarn' | 'studio' | 'runway' | 'install' | 'credits';
type FxKind = 'sparks' | 'lightning' | 'fire' | 'ice' | 'quake' | 'stars' | 'hearts' | 'shadow' | 'tap' | 'zzz';

const REVERSE_SCROLL_COOLDOWN_MS = 900;

// Exact heading math matching crates/catcursor-core/src/rig.rs + follower.rs:
// 0.0 = pure RIGHT (+X), PI = pure LEFT (-X), -PI/2 = facing CAMERA
function headingFromDelta(dx: number, dy: number): number {
  return Math.atan2(-dy / 0.62, dx);
}

export async function initRoamingCompanion(wasmUrl: string): Promise<void> {
  const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  const header = document.getElementById('site-header');
  if (header) {
    const syncHeader = () => header.classList.toggle('is-scrolled', window.scrollY > 18);
    syncHeader();
    window.addEventListener('scroll', syncHeader, { passive: true });
  }

  const host = document.getElementById('roaming-cat-host');
  const canvas = document.getElementById('roaming-cat-canvas') as HTMLCanvasElement | null;
  const hitbox = document.getElementById('roaming-cat-hitbox');
  const fxLayer = document.getElementById('global-fx-layer');
  const statusBadge = document.getElementById('pet-status-text');
  const heroOval = document.getElementById('hero-bed-visual');
  const heroPaw = document.getElementById('hero-paw-mark');
  const heroCta = document.getElementById('hero-install-cta');
  const featuresGrid = document.getElementById('features-grid');
  const featuresProgressSlot = document.getElementById('slot-features-progress');
  const featuresProgressBar = document.getElementById('features-progress-bar');
  const featureItems = Array.from(document.querySelectorAll<HTMLElement>('[data-feature-item]'));
  const walkPaws = Array.from(document.querySelectorAll<SVGElement>('[data-walk-paw]'));
  const installPawInners = Array.from(
    document.querySelectorAll<HTMLElement | SVGElement>('[data-install-paw-inner]'),
  ).sort((a, b) => Number(a.dataset.pawY ?? 0) - Number(b.dataset.pawY ?? 0));
  const trailNotes = Array.from(document.querySelectorAll<HTMLElement>('[data-trail-note]'));
  const trailHops = Array.from(document.querySelectorAll<HTMLElement>('[data-trail-hop]'));
  const installPanelBox = document.getElementById('install-panel-box');
  const installLaptop = document.getElementById('install-laptop-stage');
  const installThanks = document.getElementById('install-thanks-msg');
  const studioSection = document.getElementById('studio');
  const chapterDots = Array.from(document.querySelectorAll<HTMLAnchorElement>('[data-chapter-dot]'));
  const demoButtons = Array.from(document.querySelectorAll<HTMLButtonElement>('[data-demo-action]'));

  // Studio carousel elements (bottom arrows + dots)
  const studioDots = Array.from(document.querySelectorAll<HTMLButtonElement>('[data-studio-shot]'));
  const studioPrevBtn = document.getElementById('studio-prev-btn');
  const studioNextBtn = document.getElementById('studio-next-btn');
  const studioImg = document.getElementById('studio-preview-img') as HTMLImageElement | null;
  const studioCaption = document.getElementById('studio-preview-caption');
  const studioViewport = document.getElementById('studio-viewport');

  // Smooth animated header hide whenever dark Atelier Studio approaches the top band
  let headerHidden = false;
  const syncStudioHeader = () => {
    if (!header || !studioSection) return;
    const r = studioSection.getBoundingClientRect();
    const shouldHide = r.top <= 165 && r.bottom >= 72;
    if (shouldHide !== headerHidden) {
      headerHidden = shouldHide;
      header.classList.toggle('is-hidden', shouldHide);
    }
  };
  syncStudioHeader();

  // Pre-hide Install card & laptop before scroll reaches them so they NEVER flash & pop!
  if (!reducedMotion) {
    if (installLaptop) gsap.set(installLaptop, { opacity: 0, scale: 0.7, y: 18 });
    if (installPanelBox) gsap.set(installPanelBox, { opacity: 0, y: 34, scale: 0.95 });
  } else {
    if (installLaptop) gsap.set(installLaptop, { opacity: 1 });
    if (installPanelBox) gsap.set(installPanelBox, { opacity: 1 });
  }

  const setActiveChapterDot = (chapter: ChapterId) => {
    const mapped = chapter === 'yarn' ? 'features' : chapter === 'runway' ? 'install' : chapter;
    chapterDots.forEach((dot) => {
      if (dot.dataset.chapterDot === mapped) {
        dot.setAttribute('aria-current', 'true');
      } else {
        dot.removeAttribute('aria-current');
      }
    });
  };

  const setActiveFeature = (idx: number | null) => {
    if (featuresGrid) {
      featuresGrid.classList.toggle('features-spotlight-active', idx !== null);
    }
    featureItems.forEach((el, i) => {
      el.dataset.active = idx === i ? 'true' : 'false';
    });
  };

  const restoreFeatureCards = () => {
    setActiveFeature(null);
    featureItems.forEach((item) => {
      gsap.killTweensOf(item);
      gsap.set(item, { clearProps: 'opacity,transform' });
    });
  };

  // Dramatic in-app themed FX bursts matching Cat Cursor's real powers & 2D FX!
  const spawnFxBurst = (x: number, y: number, kind: FxKind = 'sparks', count = 10, includeRing = false) => {
    if (!fxLayer || reducedMotion) return;
    if (includeRing) {
      const ring = document.createElement('span');
      ring.className = 'absolute rounded-full border-2 border-ink';
      ring.style.width = '58px';
      ring.style.height = '26px';
      ring.style.left = `${x}px`;
      ring.style.top = `${y + 22}px`;
      ring.style.transform = 'translate(-50%, -50%) scale(0.35)';
      fxLayer.appendChild(ring);
      gsap.to(ring, {
        scale: 2.9,
        opacity: 0,
        duration: 0.62,
        ease: 'power3.out',
        onComplete: () => ring.remove(),
      });
    }

    for (let i = 0; i < count; i++) {
      const el = document.createElement('span');
      el.className = 'pointer-events-none absolute';
      el.style.left = `${x}px`;
      el.style.top = `${y}px`;

      if (kind === 'hearts') {
        el.innerHTML =
          '<svg width="16" height="16" viewBox="0 0 24 24" fill="#C23A54"><path d="M12 21s-7.2-4.6-9.4-9C.9 8.6 3.1 5 6.8 5c2 0 3.7 1 5.2 2.7C13.5 6 15.2 5 17.2 5c3.7 0 5.9 3.6 4.2 7-2.2 4.4-9.4 9-9.4 9z"/></svg>';
      } else if (kind === 'stars') {
        el.innerHTML =
          '<svg width="16" height="16" viewBox="0 0 24 24" fill="#E5B437" stroke="#0A0A0A" stroke-width="1.5"><path d="M12 2.5l2.8 5.8 6.4.9-4.6 4.5 1.1 6.3L12 17l-5.7 3 1.1-6.3L2.8 9.2l6.4-.9L12 2.5z"/></svg>';
      } else if (kind === 'lightning') {
        el.innerHTML =
          '<svg width="16" height="18" viewBox="0 0 18 22" fill="#E5B437" stroke="#0A0A0A" stroke-width="1.3"><path d="M10 1L2 12h6l-1 9 9-12h-6l0-8z"/></svg>';
      } else if (kind === 'fire') {
        el.style.width = `${10 + (i % 3) * 3}px`;
        el.style.height = el.style.width;
        el.style.borderRadius = '999px';
        el.style.backgroundColor = i % 2 === 0 ? '#E0533C' : '#F2B830';
        el.style.border = '1.5px solid #0A0A0A';
      } else if (kind === 'ice') {
        el.innerHTML =
          '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="#38B6F0" stroke-width="2.4" stroke-linecap="round"><path d="M12 2v20M2 12h20M4.9 4.9l14.2 14.2M19.1 4.9L4.9 19.1"/></svg>';
      } else if (kind === 'quake') {
        el.style.width = `${11 + (i % 3) * 4}px`;
        el.style.height = `${9 + (i % 2) * 4}px`;
        el.style.borderRadius = '3px';
        el.style.backgroundColor = i % 2 === 0 ? '#8C7A6B' : '#CBB79C';
        el.style.border = '1.8px solid #0A0A0A';
      } else if (kind === 'tap') {
        el.innerHTML =
          '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="#0A0A0A" stroke-width="2.4" stroke-linecap="round"><path d="M12 3v5M5 7l3.5 3.5M19 7l-3.5 3.5"/></svg>';
      } else if (kind === 'zzz') {
        el.textContent = i % 2 === 0 ? 'Z' : 'z';
        el.style.fontFamily = 'var(--font-display)';
        el.style.fontWeight = '900';
        el.style.fontSize = i % 2 === 0 ? '18px' : '13px';
        el.style.color = '#0A0A0A';
        el.style.textShadow = '0 0 3px #FFFFFF';
      } else if (kind === 'shadow') {
        el.style.width = `${12 + (i % 2) * 5}px`;
        el.style.height = el.style.width;
        el.style.borderRadius = '999px';
        el.style.backgroundColor = '#0A0A0A';
      } else {
        const isCrimson = i % 2 === 1;
        el.className = `pointer-events-none absolute ${i % 3 === 0 ? 'rotate-45' : 'rounded-full'} ${isCrimson ? 'bg-oval' : 'bg-ink'}`;
        el.style.width = i % 2 === 0 ? '10px' : '8px';
        el.style.height = el.style.width;
      }

      fxLayer.appendChild(el);
      if (kind === 'zzz') {
        gsap.fromTo(
          el,
          { x: (i - 0.5) * 10, y: 0, scale: 0.65, rotation: -12, opacity: 0 },
          {
            x: 24 + i * 14,
            y: -66 - i * 12,
            scale: 1.15,
            rotation: 12,
            opacity: 0,
            keyframes: [{ opacity: 0.9, duration: 0.35 }, { opacity: 0, duration: 1.25 }],
            duration: 1.6,
            ease: 'sine.out',
            onComplete: () => el.remove(),
          },
        );
        continue;
      }

      const angle = (i / count) * Math.PI * 2 + Math.random() * 0.3;
      const dist =
        (kind === 'hearts' || kind === 'stars' || kind === 'quake' ? 78 : 64) + Math.random() * 72;
      gsap.fromTo(
        el,
        { x: 0, y: 0, scale: 0.4, rotation: 0, opacity: 1 },
        {
          x: Math.cos(angle) * dist,
          y:
            Math.sin(angle) * dist -
            (kind === 'hearts' || kind === 'fire' || kind === 'quake' ? 44 : 0),
          scale: kind === 'ice' ? 1.15 : 1.25,
          rotation: kind === 'stars' || kind === 'ice' ? 240 : i % 2 === 0 ? 55 : -55,
          opacity: 0,
          duration: kind === 'ice' ? 0.95 : 0.78,
          ease: 'power3.out',
          onComplete: () => el.remove(),
        },
      );
    }
  };

  let currentStudioSlide = 0;
  const activateStudioSlide = (rawIdx: number, animate = true, pushDir = 1) => {
    const count = studioDots.length;
    if (count === 0 || !studioImg) return;
    const idx = ((rawIdx % count) + count) % count;
    const dot = studioDots[idx];
    const src = dot?.dataset.shotSrc;
    const alt = dot?.dataset.shotAlt;
    const caption = dot?.dataset.shotCaption;
    if (!src) return;

    currentStudioSlide = idx;
    const applySwap = () => {
      studioImg.src = src;
      if (alt) studioImg.alt = alt;
      if (caption && studioCaption) studioCaption.textContent = caption;
      if (studioViewport) studioViewport.setAttribute('aria-labelledby', dot.id);
      studioDots.forEach((d, i) => d.setAttribute('aria-selected', i === idx ? 'true' : 'false'));
    };

    const pressedBtn = pushDir > 0 ? studioNextBtn : studioPrevBtn;
    if (pressedBtn && !reducedMotion) {
      gsap.fromTo(
        pressedBtn,
        { scale: 1 },
        { scale: 0.82, duration: 0.12, yoyo: true, repeat: 1, ease: 'power2.out', clearProps: 'transform' },
      );
    }

    if (!animate || reducedMotion) {
      applySwap();
      return;
    }

    gsap.killTweensOf(studioImg);
    gsap.to(studioImg, {
      opacity: 0.28,
      x: -26 * pushDir,
      duration: 0.16,
      ease: 'power2.in',
      onComplete: () => {
        applySwap();
        gsap.fromTo(
          studioImg,
          { opacity: 0.28, x: 26 * pushDir },
          { opacity: 1, x: 0, duration: 0.36, ease: 'power3.out', clearProps: 'transform' },
        );
      },
    });
  };

  if (!host || !canvas) return;

  try {
    const runtime = await loadCatWasm(wasmUrl);

    const activePet = ROAMING_PETS[Math.floor(Math.random() * ROAMING_PETS.length)];
    if (statusBadge) {
      statusBadge.textContent = `Companion: ${activePet.label}`;
    }

    const cat = new WebGLCatCanvas(canvas, runtime, {
      slotId: 0,
      petId: activePet.id,
      act: ACT.Sleep,
      yaw: -1.52,
      scale: 3.35,
      shadow: 0.0,
      interactive: false,
    });

    // Slots 2..5: 4 BIGGER RANDOM buddies huddled closely on their shared 3D oval!
    const shuffledPool = [...PARTY_POOL].sort(() => Math.random() - 0.5);
    const creditsPets: WebGLCatCanvas[] = [];
    const creditsButtons = Array.from(document.querySelectorAll<HTMLButtonElement>('[data-credits-slot]'));
    const joyfulActs = [ACT.Purr, ACT.Play, ACT.LeftPaw, ACT.RightPaw, ACT.Roll, ACT.BothPaws, ACT.Stretch];

    creditsButtons.forEach((btn, idx) => {
      const cCanvas = btn.querySelector<HTMLCanvasElement>('[data-credits-canvas]');
      const petId = shuffledPool[idx % shuffledPool.length];
      const slotId = Number(btn.dataset.creditsSlot ?? idx + 2);
      if (!cCanvas) return;

      const cCat = new WebGLCatCanvas(cCanvas, runtime, {
        slotId,
        petId,
        act: joyfulActs[idx % joyfulActs.length],
        yaw: -1.57 + (idx - 1.5) * 0.18,
        scale: 1.38,
        shadow: 0.0,
        interactive: false,
      });
      if (reducedMotion) {
        cCat.setPaused(true);
        cCat.renderSingleFrame(0.016);
      }
      creditsPets.push(cCat);

      btn.addEventListener('click', () => {
        const r = btn.getBoundingClientRect();
        spawnFxBurst(r.left + r.width * 0.5, r.top + 36, 'hearts', 9, false);
        cCat.clearTempAct();
        cCat.setTargetYaw(-1.57);
        cCat.triggerTempAct(ACT.BothPaws, 1150);
        if (!reducedMotion) {
          gsap.killTweensOf(btn);
          gsap.fromTo(
            btn,
            { y: 0, scaleY: 0.9 },
            { y: -24, scaleY: 1.08, duration: 0.22, yoyo: true, repeat: 1, ease: 'power2.out', clearProps: 'transform' },
          );
        }
        // Neighbor buddy turns to look and cheers along!
        const neighborIdx = idx < creditsPets.length - 1 ? idx + 1 : idx - 1;
        const neighbor = creditsPets[neighborIdx];
        if (neighbor) {
          neighbor.clearTempAct();
          neighbor.setTargetYaw(neighborIdx > idx ? -2.75 : -0.4);
          neighbor.triggerTempAct(ACT.Play, 1100);
        }
      });
    });

    // Dynamic joyful Open Source buddy choreography: pets turn toward each other, hop, play, and celebrate!
    const creditsStage = document.getElementById('credits-party-stage');
    if (!reducedMotion && creditsPets.length >= 2) {
      let partyTick = 0;
      window.setInterval(() => {
        if (document.hidden || !creditsStage) return;
        const sr = creditsStage.getBoundingClientRect();
        const inView = sr.bottom > 40 && sr.top < window.innerHeight - 40;
        if (!inView) return;

        partyTick += 1;
        const mode = partyTick % 4;

        if (mode === 1 || mode === 3) {
          // Playful Duo Interaction: two snuggled neighbors turn toward each other, nudge, hop, and pop FX!
          const aIdx = mode === 1 ? 0 : 2;
          const bIdx = Math.min(creditsPets.length - 1, aIdx + 1);
          const petA = creditsPets[aIdx];
          const petB = creditsPets[bIdx];
          const btnA = creditsButtons[aIdx];
          const btnB = creditsButtons[bIdx];
          if (petA && petB && btnA && btnB) {
            petA.clearTempAct();
            petB.clearTempAct();
            petA.setTargetYaw(-0.35);
            petB.setTargetYaw(-2.78);
            petA.triggerTempAct(mode === 1 ? ACT.BothPaws : ACT.Meow, 1200);
            petB.triggerTempAct(mode === 1 ? ACT.Play : ACT.Roll, 1200);

            gsap.killTweensOf([btnA, btnB]);
            gsap.to(btnA, {
              x: 10,
              y: -16,
              duration: 0.28,
              yoyo: true,
              repeat: 1,
              ease: 'power2.out',
              clearProps: 'transform',
            });
            gsap.to(btnB, {
              x: -10,
              y: -16,
              duration: 0.28,
              delay: 0.08,
              yoyo: true,
              repeat: 1,
              ease: 'power2.out',
              clearProps: 'transform',
            });

            const ra = btnA.getBoundingClientRect();
            const rb = btnB.getBoundingClientRect();
            const midX = (ra.left + ra.width * 0.5 + rb.left + rb.width * 0.5) * 0.5;
            const midY = Math.min(ra.top, rb.top) + 46;
            spawnFxBurst(midX, midY, mode === 1 ? 'hearts' : 'stars', 6, false);
          }
        } else if (mode === 2) {
          // Joyful Group Wave: all 4 turn forward and do a synchronized bouncy wave!
          creditsPets.forEach((p, i) => {
            p.setTargetYaw(-1.57 + (i - 1.5) * 0.12);
            p.triggerTempAct(i % 2 === 0 ? ACT.BothPaws : ACT.Purr, 1150);
          });
          creditsButtons.forEach((b, i) => {
            gsap.killTweensOf(b);
            gsap.fromTo(
              b,
              { y: 0 },
              {
                y: -20,
                duration: 0.24,
                delay: i * 0.07,
                yoyo: true,
                repeat: 1,
                ease: 'power2.out',
                clearProps: 'transform',
              },
            );
          });
          spawnFxBurst(sr.left + sr.width * 0.5, sr.top + 60, 'stars', 8, false);
        } else {
          // Solo playful hop/roll while neighbors glance over!
          const starIdx = Math.floor(Math.random() * creditsPets.length);
          const starPet = creditsPets[starIdx];
          const starBtn = creditsButtons[starIdx];
          if (starPet && starBtn) {
            starPet.setTargetYaw(-1.57);
            starPet.triggerTempAct(Math.random() > 0.5 ? ACT.Roll : ACT.Stretch, 1300);
            gsap.killTweensOf(starBtn);
            gsap.to(starBtn, {
              y: -22,
              x: starIdx % 2 === 0 ? 10 : -10,
              duration: 0.26,
              yoyo: true,
              repeat: 1,
              ease: 'power2.out',
              clearProps: 'transform',
            });
            creditsPets.forEach((p, i) => {
              if (i !== starIdx) {
                p.setTargetYaw(i < starIdx ? -0.45 : -2.68);
                p.setAct(joyfulActs[(partyTick + i) % joyfulActs.length]);
              }
            });
          }
        }
      }, 2100);
    }

    const loveBtn = document.getElementById('credits-love-btn');
    const loveLabel = document.getElementById('credits-love-label');
    if (loveBtn) {
      let heartsSent = 0;
      loveBtn.addEventListener('click', () => {
        heartsSent += 1;
        const rect = loveBtn.getBoundingClientRect();
        spawnFxBurst(rect.left + rect.width * 0.5, rect.top, 'hearts', 14, false);
        creditsPets.forEach((p) => p.triggerTempAct(ACT.BothPaws, 1300));
        if (!reducedMotion) {
          creditsButtons.forEach((b, i) => {
            gsap.fromTo(
              b,
              { y: 0 },
              {
                y: -22,
                duration: 0.22,
                delay: i * 0.05,
                yoyo: true,
                repeat: 1,
                ease: 'power2.out',
                clearProps: 'transform',
              },
            );
          });
        }
        if (loveLabel) {
          loveLabel.textContent = heartsSent === 1 ? 'Thank you!' : `Loved x${heartsSent}`;
        }
      });
    }

    if (reducedMotion) {
      cat.setPaused(true);
      cat.renderSingleFrame(0.016);
    }

    const getViewportCenter = (el: Element | null, offsetY = 0) => {
      if (!el) return { x: window.innerWidth * 0.72, y: window.innerHeight * 0.5 };
      const r = el.getBoundingClientRect();
      return { x: r.left + r.width * 0.5, y: r.top + r.height * 0.5 + offsetY };
    };

    const getFeaturePerch = (idx: number) => {
      const el = featureItems[idx];
      if (!el) return { x: window.innerWidth * 0.5, y: window.innerHeight * 0.45 };
      const r = el.getBoundingClientRect();
      return { x: r.left + r.width * 0.5, y: r.top - 26 };
    };

    const getProgressBarPerch = () => {
      if (!featuresProgressSlot) return { x: window.innerWidth * 0.78, y: 180 };
      const r = featuresProgressSlot.getBoundingClientRect();
      return { x: r.left + r.width * 0.5, y: r.top - 40 };
    };

    // --- FLAT CEL-SHADED BALL: exact ground-contact shadow, hit cooldown, clean fall-off exit! ---
    const globalYarnEl = document.getElementById('global-yarn-ball');
    const globalYarnShadow = document.getElementById('global-yarn-shadow');
    const yarnStatus = document.getElementById('yarn-status');

    const BALL_RADIUS = 28; // matches h-14 w-14 (56px)
    const MAX_BALL_VEL = 16;
    const PET_HIT_COOLDOWN_MS = 850;

    const getYarnBounds = () => {
      const rug = document.getElementById('yarn-rug-3d');
      const rugRect = rug?.getBoundingClientRect();
      const rugVisible = rugRect && rugRect.bottom > 140 && rugRect.top < window.innerHeight - 60;
      const floorY = rugVisible
        ? Math.min(window.innerHeight - 135, rugRect.bottom - 26)
        : window.innerHeight - 70;
      return {
        minX: 54,
        maxX: Math.max(200, window.innerWidth - 54),
        minY: 96,
        floorY: Math.max(220, floorY),
      };
    };

    const yarn = {
      visible: false,
      fallingOut: false,
      secretMode: false,
      alpha: 0,
      scale: 0.45,
      x: 320,
      y: 320,
      vx: 0,
      vy: 0,
      rot: 0,
      dragging: false,
      lastPx: 0,
      lastPy: 0,
      tosses: 0,
      lastPetHitMs: 0,
    };

    const syncYarnDom = () => {
      if (!globalYarnEl || !globalYarnShadow) return;
      const bounds = getYarnBounds();
      const heightAbove = Math.max(0, bounds.floorY - yarn.y);
      const shadowScale = Math.max(0.4, 1 - heightAbove / 320) * yarn.scale;
      const shadowOpacity =
        yarn.visible && !yarn.fallingOut
          ? Math.max(0.06, 0.28 - heightAbove / 460) * yarn.alpha
          : 0;

      globalYarnEl.style.opacity = yarn.visible ? String(yarn.alpha) : '0';
      globalYarnEl.style.pointerEvents =
        yarn.visible && !yarn.fallingOut && yarn.alpha > 0.35 ? 'auto' : 'none';
      globalYarnEl.style.transform = `translate3d(${yarn.x}px, ${yarn.y}px, 0) translate(-50%, -50%) scale(${yarn.scale}) rotate(${yarn.rot}deg)`;

      // Shadow touches the EXACT bottom pixel of the 56px ball when resting at floorY!
      globalYarnShadow.style.opacity = String(shadowOpacity);
      globalYarnShadow.style.transform = `translate3d(${yarn.x}px, ${bounds.floorY + BALL_RADIUS - 1}px, 0) translate(-50%, -50%) scale(${shadowScale})`;
    };

    const revealYarnSmooth = () => {
      gsap.killTweensOf(yarn);
      yarn.visible = true;
      yarn.fallingOut = false;
      if (reducedMotion) {
        yarn.alpha = 1;
        yarn.scale = 1;
        syncYarnDom();
        return;
      }
      yarn.alpha = 0;
      yarn.scale = 0.45;
      syncYarnDom();
      gsap.to(yarn, {
        alpha: 1,
        scale: 1,
        duration: 0.52,
        ease: 'back.out(1.65)',
        onUpdate: syncYarnDom,
      });
    };

    const placeYarnOnRug = () => {
      const slot = getViewportCenter(document.getElementById('slot-yarn'), 0);
      const bounds = getYarnBounds();
      yarn.x = Math.min(bounds.maxX - 24, slot.x + 122);
      yarn.y = bounds.floorY;
      yarn.vx = 0;
      yarn.vy = 0;
      yarn.secretMode = false;
      revealYarnSmooth();
    };

    const releaseYarnOffscreen = () => {
      if (!yarn.visible || yarn.secretMode) return;
      yarn.dragging = false;
      yarn.fallingOut = true;
      yarn.vy = Math.max(yarn.vy, 4);
    };

    if (globalYarnEl) {
      globalYarnEl.addEventListener('pointerdown', (e) => {
        if (yarn.fallingOut) return;
        yarn.dragging = true;
        yarn.vx = 0;
        yarn.vy = 0;
        yarn.lastPx = e.clientX;
        yarn.lastPy = e.clientY;
        globalYarnEl.setPointerCapture(e.pointerId);
        cat.triggerTempAct(ACT.Play, 1200);
      });

      globalYarnEl.addEventListener('pointermove', (e) => {
        if (!yarn.dragging) return;
        const bounds = getYarnBounds();
        const nx = Math.max(bounds.minX, Math.min(bounds.maxX, e.clientX));
        const ny = Math.max(bounds.minY, Math.min(bounds.floorY, e.clientY));
        yarn.vx = Math.max(-MAX_BALL_VEL, Math.min(MAX_BALL_VEL, (e.clientX - yarn.lastPx) * 0.8));
        yarn.vy = Math.max(-MAX_BALL_VEL, Math.min(MAX_BALL_VEL, (e.clientY - yarn.lastPy) * 0.8));
        yarn.lastPx = e.clientX;
        yarn.lastPy = e.clientY;
        yarn.x = nx;
        yarn.y = ny;
        yarn.rot += yarn.vx * 1.4;
        syncYarnDom();
      });

      const releaseYarn = () => {
        if (!yarn.dragging) return;
        yarn.dragging = false;
        yarn.tosses += 1;
        if (Math.hypot(yarn.vx, yarn.vy) < 3.5) {
          yarn.vx = (yarn.x > window.innerWidth * 0.5 ? -1 : 1) * 12;
          yarn.vy = -13.5;
        }
        cat.triggerTempAct(ACT.BothPaws, 1100);
        if (yarnStatus) {
          yarnStatus.textContent =
            yarn.tosses === 1
              ? 'Ball is live! Drag and fling it across the stage.'
              : `Ball tossed ${yarn.tosses} times.`;
        }
      };

      globalYarnEl.addEventListener('pointerup', releaseYarn);
      globalYarnEl.addEventListener('pointercancel', releaseYarn);
    }

    // --- CHAPTER STATE MACHINE, GAZE, NAV-JUMP GUARD & REVERSE-SCROLL HIDING ---
    const isMobile = () => window.innerWidth < 640;
    let activeChapter: ChapterId = 'hero';
    let isAnimating = false;
    let isNavJumping = false;
    let navJumpTimer: number | null = null;
    let pendingNavFinish: (() => void) | null = null;
    let activeSeq: gsap.core.Timeline | null = null;
    let heroExited = false;
    let heroAwake = false;
    let heroReactionIdx = 0;
    const pointerPos = { x: window.innerWidth * 0.5, y: window.innerHeight * 0.45 };
    let hoveredHeaderTarget: { x: number; y: number } | null = null;
    let currentFeatureStep = -1;
    let currentRunwayStep = -1;
    let yarnEntered = false;
    let studioEntered = false;
    let installEntered = false;
    let hiddenForReverse = false;
    let lastScrollY = window.scrollY;
    let reverseSettleTimer: number | null = null;
    const revealedPawSet = new Set<SVGElement>();
    const revealedRunwayPawSet = new Set<number>();
    const revealedNoteSet = new Set<number>();

    window.addEventListener(
      'pointermove',
      (e) => {
        if (e.pointerType !== 'mouse') return;
        pointerPos.x = e.clientX;
        pointerPos.y = e.clientY;
      },
      { passive: true },
    );

    if (header) {
      header.querySelectorAll<HTMLElement>('a, button').forEach((navItem) => {
        navItem.addEventListener('pointerenter', () => {
          const r = navItem.getBoundingClientRect();
          hoveredHeaderTarget = { x: r.left + r.width * 0.5, y: r.top + r.height * 0.5 };
          if (activeChapter === 'hero' && !heroExited && !heroAwake && !isAnimating) {
            cat.triggerTempAct(ACT.Wake, 520);
          }
        });
        navItem.addEventListener('pointerleave', () => {
          hoveredHeaderTarget = null;
        });
      });
      header.addEventListener('pointerleave', () => {
        hoveredHeaderTarget = null;
      });
    }

    type AnchorFn = () => { x: number; y: number; scale: number; act: number; yaw: number };
    const anchorHero: AnchorFn = () => {
      const p = getViewportCenter(document.getElementById('slot-hero-bed'), isMobile() ? -4 : -10);
      const scale = isMobile() ? 2.45 : 3.35;
      if (hoveredHeaderTarget) {
        return {
          x: p.x,
          y: p.y,
          scale,
          act: ACT.Idle,
          yaw: headingFromDelta(hoveredHeaderTarget.x - p.x, hoveredHeaderTarget.y - p.y),
        };
      }
      if (heroAwake) {
        return {
          x: p.x,
          y: p.y,
          scale,
          act: ACT.Idle,
          yaw: headingFromDelta(pointerPos.x - p.x, pointerPos.y - p.y),
        };
      }
      return { x: p.x, y: p.y, scale, act: ACT.Sleep, yaw: -1.52 };
    };
    const anchorHeroOffscreen: AnchorFn = () => {
      const p = getViewportCenter(document.getElementById('slot-hero-bed'), -10);
      return { x: window.innerWidth + 340, y: p.y + 10, scale: isMobile() ? 1.7 : 2.2, act: ACT.Idle, yaw: 0.0 };
    };
    const anchorFeatureCard = (idx: number): AnchorFn => () => {
      const p = getFeaturePerch(idx);
      return { x: p.x, y: p.y, scale: isMobile() ? 1.24 : 1.48, act: ACT.Idle, yaw: -1.57 };
    };
    const anchorProgressBar: AnchorFn = () => {
      const p = getProgressBarPerch();
      return { x: p.x, y: p.y, scale: isMobile() ? 1.24 : 1.48, act: ACT.Idle, yaw: -1.57 };
    };
    const anchorYarn: AnchorFn = () => {
      const p = getViewportCenter(document.getElementById('slot-yarn'), isMobile() ? -52 : -74);
      const yaw = yarn.visible && !yarn.fallingOut ? headingFromDelta(yarn.x - p.x, yarn.y - p.y) : -1.25;
      return { x: p.x, y: p.y, scale: isMobile() ? 1.45 : 1.78, act: ACT.Play, yaw };
    };
    const anchorStudio: AnchorFn = () => {
      const p = getViewportCenter(document.getElementById('slot-studio'), -34);
      return { x: p.x, y: p.y, scale: isMobile() ? 1.16 : 1.38, act: ACT.Purr, yaw: -0.35 };
    };
    const anchorRunwayNote = (idx: number): AnchorFn => () => {
      const hop = trailHops[idx] ?? trailNotes[idx] ?? null;
      const p = getViewportCenter(hop, -18);
      return { x: p.x, y: p.y, scale: isMobile() ? 1.22 : 1.46, act: ACT.Idle, yaw: -1.57 };
    };
    const anchorInstall: AnchorFn = () => {
      const p = getViewportCenter(document.getElementById('slot-install'), 2);
      // Joyful dancing/playful mood on the download section!
      return { x: p.x, y: p.y, scale: isMobile() ? 1.28 : 1.52, act: ACT.Play, yaw: -1.52 };
    };

    let currentAnchor: AnchorFn = anchorHero;

    const initPos = anchorHero();
    const cur = { x: initPos.x, y: initPos.y, scale: initPos.scale };
    const setHostX = gsap.quickSetter(host, 'x', 'px');
    const setHostY = gsap.quickSetter(host, 'y', 'px');
    setHostX(cur.x);
    setHostY(cur.y);

    const syncCurToDom = () => {
      setHostX(cur.x);
      setHostY(cur.y);
      cat.setScale(cur.scale);
    };

    const setHostVisible = (visible: boolean) => {
      gsap.to(host, { opacity: visible ? 1 : 0, duration: 0.24, ease: 'power2.out' });
      if (hitbox) hitbox.style.pointerEvents = visible ? 'auto' : 'none';
    };

    const revealWalkPawsUpToX = (petX: number) => {
      walkPaws.forEach((paw) => {
        if (revealedPawSet.has(paw)) return;
        const r = paw.getBoundingClientRect();
        if (petX >= r.left + r.width * 0.5) {
          revealedPawSet.add(paw);
          if (reducedMotion) {
            paw.style.opacity = '0.7';
          } else {
            gsap.fromTo(
              paw,
              { opacity: 0, scale: 0.3 },
              { opacity: 0.72, scale: 1, duration: 0.32, ease: 'back.out(2.2)' },
            );
          }
        }
      });
    };

    const resetWalkPaws = () => {
      revealedPawSet.clear();
      walkPaws.forEach((paw) => {
        gsap.killTweensOf(paw);
        paw.style.opacity = '0';
      });
    };

    const syncAnchorNow = () => {
      if (isAnimating) return;
      const a = currentAnchor();
      cur.x = a.x;
      cur.y = a.y;
      cur.scale += (a.scale - cur.scale) * 0.22;
      syncCurToDom();
      const targetYaw =
        hoveredHeaderTarget && !hiddenForReverse
          ? headingFromDelta(hoveredHeaderTarget.x - cur.x, hoveredHeaderTarget.y - cur.y)
          : a.yaw;
      cat.setTargetYaw(targetYaw);
      cat.setAct(a.act);
    };

    const stopActiveSeq = () => {
      if (activeSeq) {
        activeSeq.kill();
        activeSeq = null;
      }
      gsap.killTweensOf(cur);
      gsap.killTweensOf(canvas);
      gsap.set(canvas, { opacity: 1, scale: 1, scaleX: 1, scaleY: 1, x: 0, y: 0 });
      cat.clearTempAct();
      isAnimating = false;
    };

    const snapToAnchor = (anchor: AnchorFn) => {
      stopActiveSeq();
      currentAnchor = anchor;
      const a = anchor();
      cur.x = a.x;
      cur.y = a.y;
      cur.scale = a.scale;
      syncCurToDom();
      cat.setTargetYaw(a.yaw);
      cat.setAct(a.act);
      if (reducedMotion) cat.renderSingleFrame(0.016);
    };

    // Detect reverse scroll (scrolling UP): hide pet cleanly during reverse travel,
    // and gently re-show it ONLY when back at Hero or after stopping for 900ms on a section!
    window.addEventListener(
      'scroll',
      () => {
        syncStudioHeader();

        const y = window.scrollY;
        const goingUp = y < lastScrollY - 2;
        const goingDown = y > lastScrollY + 4;
        lastScrollY = y;

        if (isNavJumping) {
          if (navJumpTimer && pendingNavFinish) {
            window.clearTimeout(navJumpTimer);
            navJumpTimer = window.setTimeout(pendingNavFinish, 160);
          }
          return;
        }

        if (goingUp && activeChapter !== 'hero') {
          if (!hiddenForReverse) {
            hiddenForReverse = true;
            stopActiveSeq();
            setHostVisible(false);
          }
          if (reverseSettleTimer) window.clearTimeout(reverseSettleTimer);
          reverseSettleTimer = window.setTimeout(() => {
            if (activeChapter !== 'credits') {
              hiddenForReverse = false;
              syncAnchorNow();
              setHostVisible(true);
            }
          }, REVERSE_SCROLL_COOLDOWN_MS);
        } else if (goingDown && hiddenForReverse && activeChapter !== 'credits') {
          if (reverseSettleTimer) window.clearTimeout(reverseSettleTimer);
          hiddenForReverse = false;
          syncAnchorNow();
          setHostVisible(true);
        }

        syncAnchorNow();
      },
      { passive: true },
    );

    // --- CHAPTER SEQUENCES ---

    const runHeroExit = () => {
      if (heroExited) return;
      heroExited = true;
      if (heroOval) heroOval.dataset.occupied = 'false';
      if (reducedMotion) {
        snapToAnchor(anchorHeroOffscreen);
        return;
      }
      stopActiveSeq();
      gsap.killTweensOf(canvas);
      gsap.set(canvas, { opacity: 1, scale: 1, scaleX: 1, scaleY: 1, y: 0 });
      isAnimating = true;
      currentAnchor = anchorHeroOffscreen;

      const tl = gsap.timeline({
        onComplete: () => {
          isAnimating = false;
          activeSeq = null;
        },
      });
      tl.call(() => {
        cat.setTargetYaw(-1.6);
        cat.setAct(ACT.Wake);
        if (heroCta) {
          gsap.fromTo(
            heroCta,
            { scale: 1 },
            { scale: 1.06, duration: 0.2, yoyo: true, repeat: 1, ease: 'power2.out', clearProps: 'transform' },
          );
        }
      });
      tl.to({}, { duration: 0.38 });
      tl.to(cur, {
        x: () => window.innerWidth + 340,
        y: () => getViewportCenter(document.getElementById('slot-hero-bed'), 4).y,
        scale: 2.2,
        duration: 1.25,
        ease: 'power1.inOut',
        onStart: () => {
          cat.setTargetYaw(0.0);
          cat.setAct(ACT.Walk);
        },
        onUpdate: syncCurToDom,
      });
      activeSeq = tl;
    };

    const runHeroReturn = () => {
      activeChapter = 'hero';
      setActiveChapterDot('hero');
      hiddenForReverse = false;
      if (reverseSettleTimer) window.clearTimeout(reverseSettleTimer);
      setHostVisible(true);
      restoreFeatureCards();
      resetWalkPaws();
      currentFeatureStep = -1;
      currentRunwayStep = -1;
      yarnEntered = false;
      studioEntered = false;
      installEntered = false;
      releaseYarnOffscreen();
      heroExited = false;
      heroAwake = false;
      if (heroOval) heroOval.dataset.occupied = 'true';
      snapToAnchor(anchorHero);
    };

    const goToFeatureStep = (step: number) => {
      if (isNavJumping || step === currentFeatureStep || hiddenForReverse) return;
      const prevStep = currentFeatureStep;
      currentFeatureStep = step;
      activeChapter = 'features';
      setActiveChapterDot('features');
      setHostVisible(true);
      if (heroOval) heroOval.dataset.occupied = 'false';

      if (featuresProgressBar) {
        featuresProgressBar.style.width = `${step === 0 ? 33 : step === 1 ? 66 : 100}%`;
      }

      if (reducedMotion) {
        walkPaws.forEach((p) => (p.style.opacity = '0.7'));
        setActiveFeature(step <= 2 ? step : null);
        snapToAnchor(step <= 2 ? anchorFeatureCard(step) : anchorProgressBar);
        return;
      }

      stopActiveSeq();
      gsap.killTweensOf(canvas);
      gsap.set(canvas, { opacity: 1, scale: 1, scaleX: 1, scaleY: 1, y: 0 });
      isAnimating = true;

      if (step <= 2) {
        const destAnchor = anchorFeatureCard(step);
        currentAnchor = destAnchor;

        if (prevStep === -1) {
          resetWalkPaws();
          const p0 = getFeaturePerch(step);
          cur.x = -200;
          cur.y = p0.y;
          cur.scale = 1.48;
          syncCurToDom();
        }

        const goingRight = step >= prevStep;
        const tl = gsap.timeline({
          onComplete: () => {
            isAnimating = false;
            activeSeq = null;
            setActiveFeature(step);
            const card = featureItems[step];
            if (card) {
              gsap.fromTo(
                card,
                { y: 16, rotation: -1.5 },
                { y: 0, rotation: 0, duration: 0.42, ease: 'back.out(1.8)', clearProps: 'transform' },
              );
            }
            cat.setTargetYaw(-1.57);
            cat.setAct(ACT.Idle);
            cat.triggerTempAct(step === 1 ? ACT.RightPaw : ACT.LeftPaw, 580);
          },
        });

        tl.to(cur, {
          x: () => destAnchor().x,
          y: () => destAnchor().y,
          scale: 1.48,
          duration: 0.85,
          ease: 'power2.inOut',
          onStart: () => {
            cat.setTargetYaw(goingRight ? 0.0 : Math.PI);
            cat.setAct(ACT.Walk);
          },
          onUpdate: () => {
            syncCurToDom();
            if (goingRight) revealWalkPawsUpToX(cur.x - 16);
          },
        });
        activeSeq = tl;
      } else {
        currentAnchor = anchorProgressBar;
        revealWalkPawsUpToX(window.innerWidth);
        restoreFeatureCards();

        const jump = { t: 0, sx: cur.x, sy: cur.y };
        const tl = gsap.timeline({
          onComplete: () => {
            isAnimating = false;
            activeSeq = null;
            const dest = anchorProgressBar();
            cur.x = dest.x;
            cur.y = dest.y;
            syncCurToDom();
            spawnFxBurst(dest.x, dest.y + 30, 'stars', 8, false);
            if (featuresProgressSlot) {
              gsap.fromTo(
                featuresProgressSlot,
                { y: 7 },
                { y: 0, duration: 0.5, ease: 'elastic.out(1.2, 0.48)', clearProps: 'transform' },
              );
            }
            gsap.fromTo(
              canvas,
              { scaleX: 1.18, scaleY: 0.82 },
              { scaleX: 1, scaleY: 1, duration: 0.45, ease: 'elastic.out(1.2, 0.52)' },
            );
            cat.setTargetYaw(-1.57);
            cat.setAct(ACT.Idle);
            cat.triggerTempAct(ACT.BothPaws, 820);
          },
        });

        tl.to(jump, {
          t: 1,
          duration: 0.68,
          ease: 'power2.inOut',
          onStart: () => {
            const dest = getProgressBarPerch();
            cat.setTargetYaw(headingFromDelta(dest.x - jump.sx, dest.y - jump.sy));
            cat.setAct(ACT.Run);
          },
          onUpdate: () => {
            const dest = getProgressBarPerch();
            const arcY = -Math.sin(jump.t * Math.PI) * 95;
            cur.x = jump.sx + (dest.x - jump.sx) * jump.t;
            cur.y = jump.sy + (dest.y - jump.sy) * jump.t + arcY;
            cur.scale = 1.48;
            syncCurToDom();
          },
        });
        activeSeq = tl;
      }
    };

    const runYarnDrop = () => {
      if (isNavJumping) return;
      activeChapter = 'yarn';
      setActiveChapterDot('yarn');
      restoreFeatureCards();
      currentFeatureStep = -1;
      if (heroOval) heroOval.dataset.occupied = 'false';
      if (hiddenForReverse) {
        currentAnchor = anchorYarn;
        placeYarnOnRug();
        return;
      }
      setHostVisible(true);

      if (yarnEntered) {
        currentAnchor = anchorYarn;
        if (!yarn.visible || yarn.fallingOut) placeYarnOnRug();
        return;
      }
      yarnEntered = true;
      placeYarnOnRug();

      if (reducedMotion) {
        snapToAnchor(anchorYarn);
        return;
      }

      stopActiveSeq();
      gsap.killTweensOf(canvas);
      gsap.set(canvas, { opacity: 1, scale: 1, scaleX: 1, scaleY: 1, y: 0 });
      isAnimating = true;
      currentAnchor = anchorYarn;

      const dest = anchorYarn();
      cur.x = dest.x;
      cur.y = -220;
      cur.scale = dest.scale;
      syncCurToDom();

      const tl = gsap.timeline({
        onComplete: () => {
          isAnimating = false;
          activeSeq = null;
          const landed = anchorYarn();
          spawnFxBurst(landed.x, landed.y + 42, 'stars', 12, true);
          gsap.fromTo(
            canvas,
            { scaleX: 1.28, scaleY: 0.72 },
            { scaleX: 1, scaleY: 1, duration: 0.58, ease: 'elastic.out(1.3, 0.45)' },
          );
          if (!yarn.dragging) {
            yarn.vy = -12.5;
            yarn.vx = 4.8;
          }
          gsap.fromTo(
            demoButtons,
            { y: 14, rotation: -1.5, scale: 0.95 },
            { y: 0, rotation: 0, scale: 1, duration: 0.48, stagger: 0.06, ease: 'back.out(1.6)', clearProps: 'transform' },
          );
          cat.setTargetYaw(landed.yaw);
          cat.setAct(ACT.Play);
        },
      });

      tl.to(cur, {
        x: () => anchorYarn().x,
        y: () => anchorYarn().y,
        duration: 0.62,
        ease: 'power3.in',
        onStart: () => {
          cat.setTargetYaw(-1.57);
          cat.setAct(ACT.Fall);
        },
        onUpdate: syncCurToDom,
      });

      activeSeq = tl;
    };

    const runStudioEntry = () => {
      if (isNavJumping) return;
      activeChapter = 'studio';
      setActiveChapterDot('studio');
      restoreFeatureCards();
      releaseYarnOffscreen();
      if (hiddenForReverse) {
        currentAnchor = anchorStudio;
        return;
      }
      setHostVisible(true);

      if (studioEntered) {
        currentAnchor = anchorStudio;
        return;
      }
      studioEntered = true;

      if (reducedMotion) {
        snapToAnchor(anchorStudio);
        return;
      }

      stopActiveSeq();
      gsap.killTweensOf(canvas);
      gsap.set(canvas, { opacity: 1, scale: 1, scaleX: 1, scaleY: 1, y: 0 });
      isAnimating = true;
      currentAnchor = anchorStudio;

      const dest = anchorStudio();
      cur.x = window.innerWidth + 180;
      cur.y = dest.y;
      cur.scale = dest.scale;
      syncCurToDom();

      const tl = gsap.timeline({
        onComplete: () => {
          isAnimating = false;
          activeSeq = null;
          cat.setTargetYaw(dest.yaw);
          cat.setAct(ACT.Purr);
        },
      });
      tl.to(cur, {
        x: () => anchorStudio().x,
        y: () => anchorStudio().y,
        duration: 0.88,
        ease: 'power2.out',
        onStart: () => {
          cat.setTargetYaw(Math.PI);
          cat.setAct(ACT.Walk);
        },
        onUpdate: syncCurToDom,
      });
      activeSeq = tl;
    };

    // Curved Paw Runway: progressively reveals paws + pet hops note-by-note (0 -> 1 -> 2)!
    const revealRunwayNote = (idx: number) => {
      if (revealedNoteSet.has(idx)) return;
      const note = trailNotes[idx];
      if (!note) return;
      revealedNoteSet.add(idx);
      if (reducedMotion) {
        gsap.set(note, { opacity: 1, y: 0, scale: 1 });
        return;
      }
      gsap.fromTo(
        note,
        { opacity: 0, y: 26, scale: 0.88, rotation: idx % 2 === 0 ? -2.5 : 2.5 },
        {
          opacity: 1,
          y: 0,
          scale: 1,
          rotation: 0,
          duration: 0.56,
          ease: 'back.out(1.7)',
          clearProps: 'transform',
        },
      );
    };

    const revealRunwayPawsByProgress = (progress: number) => {
      const total = installPawInners.length;
      if (total === 0) return;
      const targetCount = Math.min(total, Math.ceil(progress * (total + 1.5)));
      for (let i = 0; i < targetCount; i++) {
        if (revealedRunwayPawSet.has(i)) continue;
        revealedRunwayPawSet.add(i);
        const el = installPawInners[i];
        if (!el) continue;
        if (reducedMotion) {
          el.style.opacity = '0.85';
        } else {
          gsap.fromTo(
            el,
            { opacity: 0, scale: 0.72, y: 6 },
            { opacity: 0.85, scale: 1, y: 0, duration: 0.68, ease: 'power2.out' },
          );
        }
      }
    };

    const goToRunwayStep = (step: number) => {
      if (isNavJumping || step === currentRunwayStep || hiddenForReverse || installEntered) return;
      const prevStep = currentRunwayStep;
      currentRunwayStep = step;
      activeChapter = 'runway';
      setActiveChapterDot('runway');
      setHostVisible(true);

      const destAnchor = anchorRunwayNote(step);
      if (reducedMotion) {
        revealRunwayNote(step);
        snapToAnchor(destAnchor);
        return;
      }

      stopActiveSeq();
      isAnimating = true;
      currentAnchor = destAnchor;

      // Keep BOTH origin and destination live on every frame so scroll motion preserves a clean arc!
      const topPawEl = document.querySelector<HTMLElement>('[data-install-paw-pos="0"]');
      const getOrigin = () => {
        if (prevStep >= 0) return anchorRunwayNote(prevStep)();
        if (topPawEl) {
          const p = getViewportCenter(topPawEl, -18);
          return { x: p.x, y: p.y };
        }
        const d = destAnchor();
        return { x: window.innerWidth * 0.5, y: d.y - 110 };
      };

      const startPos = getOrigin();
      cur.x = startPos.x;
      cur.y = startPos.y;
      cur.scale = destAnchor().scale;
      syncCurToDom();

      const jump = { t: 0 };
      const tl = gsap.timeline({
        onComplete: () => {
          isAnimating = false;
          activeSeq = null;
          const landed = destAnchor();
          cur.x = landed.x;
          cur.y = landed.y;
          syncCurToDom();
          revealRunwayNote(step);
          spawnFxBurst(landed.x, landed.y + 22, step === 1 ? 'stars' : 'tap', 7, false);
          gsap.fromTo(
            canvas,
            { scaleX: 1.18, scaleY: 0.84 },
            { scaleX: 1, scaleY: 1, duration: 0.4, ease: 'elastic.out(1.2, 0.5)' },
          );
          cat.setTargetYaw(-1.57);
          cat.setAct(ACT.Idle);
          cat.triggerTempAct(step === 0 ? ACT.Meow : step === 1 ? ACT.RightPaw : ACT.BothPaws, 780);
        },
      });

      tl.to(jump, {
        t: 1,
        duration: 0.78,
        ease: 'power2.inOut',
        onStart: () => {
          const orig = getOrigin();
          const target = destAnchor();
          cat.setTargetYaw(headingFromDelta(target.x - orig.x, target.y - orig.y));
          cat.setAct(ACT.Run);
        },
        onUpdate: () => {
          const orig = getOrigin();
          const target = destAnchor();
          const arcY = -Math.sin(jump.t * Math.PI) * 115;
          cur.x = orig.x + (target.x - orig.x) * jump.t;
          cur.y = orig.y + (target.y - orig.y) * jump.t + arcY;
          cur.scale = target.scale;
          syncCurToDom();
        },
      });

      activeSeq = tl;
    };

    // Chapter 5: Pet leaps cleanly from the last runway note onto the Laptop -> Reveals OS card -> Dances!
    const runInstallEntry = () => {
      if (isNavJumping) return;
      activeChapter = 'install';
      setActiveChapterDot('install');
      restoreFeatureCards();
      releaseYarnOffscreen();
      revealRunwayPawsByProgress(1);
      trailNotes.forEach((_, idx) => revealRunwayNote(idx));

      if (hiddenForReverse) {
        currentAnchor = anchorInstall;
        if (installLaptop) gsap.set(installLaptop, { opacity: 1, clearProps: 'transform' });
        if (installPanelBox) gsap.set(installPanelBox, { opacity: 1, clearProps: 'transform' });
        return;
      }
      setHostVisible(true);

      if (installEntered) {
        currentAnchor = anchorInstall;
        if (installLaptop) gsap.set(installLaptop, { opacity: 1, clearProps: 'transform' });
        if (installPanelBox) gsap.set(installPanelBox, { opacity: 1, clearProps: 'transform' });
        return;
      }
      installEntered = true;

      if (reducedMotion) {
        if (installLaptop) gsap.set(installLaptop, { opacity: 1, clearProps: 'transform' });
        if (installPanelBox) gsap.set(installPanelBox, { opacity: 1, clearProps: 'transform' });
        snapToAnchor(anchorInstall);
        return;
      }

      stopActiveSeq();
      gsap.killTweensOf(canvas);
      gsap.set(canvas, { opacity: 1, scale: 1, scaleX: 1, scaleY: 1, y: 0 });
      isAnimating = true;
      currentAnchor = anchorInstall;

      const dest = anchorInstall();
      // Start smoothly from last runway note if visible, otherwise drop gracefully from above
      const startX = currentRunwayStep >= 0 ? cur.x : dest.x;
      const startY = currentRunwayStep >= 0 ? Math.min(cur.y, dest.y - 90) : -140;
      const leap = { t: 0, sx: startX, sy: startY };

      const tl = gsap.timeline({
        onComplete: () => {
          isAnimating = false;
          activeSeq = null;
          const landed = anchorInstall();
          cur.x = landed.x;
          cur.y = landed.y;
          syncCurToDom();
          cat.setTargetYaw(landed.yaw);
          cat.setAct(ACT.Play); // Happy joyful dance on Install!
        },
      });

      tl.to(leap, {
        t: 1,
        duration: 0.78,
        ease: 'power2.inOut',
        onStart: () => {
          const target = anchorInstall();
          cat.setTargetYaw(headingFromDelta(target.x - leap.sx, target.y - leap.sy));
          cat.setAct(currentRunwayStep >= 0 ? ACT.Run : ACT.Fall);
        },
        onUpdate: () => {
          const target = anchorInstall();
          const arcY = -Math.sin(leap.t * Math.PI) * 140;
          cur.x = leap.sx + (target.x - leap.sx) * leap.t;
          cur.y = leap.sy + (target.y - leap.sy) * leap.t + arcY;
          cur.scale = target.scale;
          syncCurToDom();
        },
      });

      tl.call(() => {
        const p = anchorInstall();
        spawnFxBurst(p.x, p.y + 30, 'stars', 12, true);
        spawnFxBurst(p.x, p.y + 10, 'tap', 6, false);
        cat.triggerTempAct(ACT.BothPaws, 820);
        if (installLaptop) {
          gsap.to(installLaptop, {
            opacity: 1,
            scale: 1,
            y: 0,
            duration: 0.52,
            ease: 'back.out(1.9)',
            clearProps: 'transform',
          });
        }
        if (installPanelBox) {
          gsap.to(installPanelBox, {
            opacity: 1,
            y: 0,
            scale: 1,
            duration: 0.72,
            delay: 0.12,
            ease: 'power3.out',
            clearProps: 'transform',
          });
        }
      });
      tl.to({}, { duration: 0.55 });

      activeSeq = tl;
    };

    // Joyful hop RIGHT ON THE LAPTOP when switching OS tabs (kill prior tween so zero double-tap!)
    const triggerLaptopTabJump = (idx: number) => {
      const a = anchorInstall();
      cat.triggerTempAct(idx % 2 === 0 ? ACT.BothPaws : ACT.Roll, 950);
      spawnFxBurst(a.x, a.y + 20, 'stars', 8, false);
      if (reducedMotion) return;
      gsap.killTweensOf(canvas);
      gsap.fromTo(
        canvas,
        { y: 0, scaleY: 0.88 },
        { y: -28, scaleY: 1.08, duration: 0.2, yoyo: true, repeat: 1, ease: 'power2.out', clearProps: 'transform' },
      );
      if (installLaptop) {
        gsap.killTweensOf(installLaptop);
        gsap.fromTo(
          installLaptop,
          { y: 4, scaleX: 1.06 },
          { y: 0, scaleX: 1, duration: 0.36, ease: 'elastic.out(1.2, 0.5)', clearProps: 'transform' },
        );
      }
    };

    // --- 5 EXAGGERATED FULL-SCREEN PLAYGROUND SPECTACLES (with real-app superpower FX!) ---
    const runExaggeratedTrick = (action: string) => {
      if (reducedMotion) {
        cat.triggerTempAct(ACT.BothPaws, 1000);
        return;
      }

      if (action === 'yarn') {
        const bounds = getYarnBounds();
        yarn.secretMode = false;
        const slot = anchorYarn();
        yarn.x = slot.x;
        yarn.y = Math.min(bounds.floorY - 20, slot.y);
        yarn.vx = (Math.random() > 0.5 ? 1 : -1) * 14;
        yarn.vy = -15;
        revealYarnSmooth();
        cat.triggerTempAct(ACT.BothPaws, 900);
        spawnFxBurst(slot.x, slot.y, 'stars', 10, true);
        if (yarnStatus) yarnStatus.textContent = 'Ball launched! Catch and fling it.';
        return;
      }

      stopActiveSeq();
      isAnimating = true;
      currentAnchor = anchorYarn;
      const w = window.innerWidth;
      const bounds = getYarnBounds();
      const home = anchorYarn();

      // If previous trick was interrupted mid-flight offscreen (e.g. bowling/vanish), cleanly recenter first!
      if (cur.x < 36 || cur.x > w - 36 || cur.y < 54 || cur.y > window.innerHeight - 36) {
        cur.x = home.x;
        cur.y = home.y;
        cur.scale = home.scale;
        syncCurToDom();
      }

      const tl = gsap.timeline({
        onComplete: () => {
          isAnimating = false;
          activeSeq = null;
          const a = anchorYarn();
          cur.x = a.x;
          cur.y = a.y;
          cur.scale = a.scale;
          syncCurToDom();
          cat.setTargetYaw(a.yaw);
          cat.setAct(ACT.Play);
        },
      });

      if (action === 'zoomies') {
        // Voltpaw Lightning Zoomies across the screen!
        const pts = [
          { x: w * 0.86, y: bounds.minY + 120 },
          { x: w * 0.14, y: bounds.floorY - 40 },
          { x: w * 0.84, y: bounds.floorY - 40 },
          { x: w * 0.16, y: bounds.minY + 120 },
          { x: home.x, y: home.y },
        ];
        pts.forEach((pt, idx) => {
          tl.to(cur, {
            x: pt.x,
            y: pt.y,
            duration: idx === pts.length - 1 ? 0.55 : 0.44,
            ease: 'power1.inOut',
            onStart: () => {
              cat.setTargetYaw(headingFromDelta(pt.x - cur.x, pt.y - cur.y));
              cat.setAct(ACT.Run);
              spawnFxBurst(cur.x, cur.y, 'lightning', 8, false);
            },
            onUpdate: syncCurToDom,
          });
        });
      } else if (action === 'bowling') {
        // Emberfox Fire Roll Bowling!
        if (!yarn.visible || yarn.fallingOut) revealYarnSmooth();
        cur.x = -120;
        cur.y = home.y;
        syncCurToDom();
        tl.to(cur, {
          x: w + 120,
          y: home.y,
          duration: 1.05,
          ease: 'power2.in',
          onStart: () => {
            cat.setTargetYaw(0.0);
            cat.setAct(ACT.Roll);
          },
          onUpdate: () => {
            syncCurToDom();
            const now = performance.now();
            if (Math.hypot(yarn.x - cur.x, yarn.y - cur.y) < 105 && now - yarn.lastPetHitMs > PET_HIT_COOLDOWN_MS) {
              yarn.lastPetHitMs = now;
              yarn.vx = 15;
              yarn.vy = -14;
              spawnFxBurst(yarn.x, yarn.y, 'fire', 14, true);
            }
          },
        });
        tl.call(() => {
          cur.x = -120;
          syncCurToDom();
        });
        tl.to(cur, {
          x: () => anchorYarn().x,
          y: () => anchorYarn().y,
          duration: 0.65,
          ease: 'power2.out',
          onStart: () => {
            cat.setTargetYaw(0.0);
            cat.setAct(ACT.Walk);
          },
          onUpdate: syncCurToDom,
        });
      } else if (action === 'ice') {
        // Frostbun Ice Flurry Glide across the viewport scattering crystal snowflakes!
        const glidePts = [
          { x: w * 0.16, y: bounds.floorY - 56 },
          { x: w * 0.82, y: bounds.minY + 135 },
          { x: w * 0.22, y: bounds.minY + 145 },
          { x: home.x, y: home.y },
        ];
        glidePts.forEach((pt, idx) => {
          tl.to(cur, {
            x: pt.x,
            y: pt.y,
            duration: idx === glidePts.length - 1 ? 0.62 : 0.56,
            ease: 'sine.inOut',
            onStart: () => {
              cat.setTargetYaw(headingFromDelta(pt.x - cur.x, pt.y - cur.y));
              cat.setAct(idx % 2 === 0 ? ACT.Run : ACT.Play);
              spawnFxBurst(cur.x, cur.y, 'ice', 10, idx === 0);
            },
            onUpdate: syncCurToDom,
            onComplete: () => {
              spawnFxBurst(cur.x, cur.y, 'ice', 8, false);
            },
          });
        });
      } else if (action === 'quake') {
        // Quake Groundslam: sky-high leap + heavy rock impact shaking wrapper (preserving 3D rotateX on rug!)
        const rugWrap = document.getElementById('yarn-rug-wrap');
        tl.to(cur, {
          y: bounds.minY + 40,
          duration: 0.45,
          ease: 'power2.out',
          onStart: () => {
            cat.setTargetYaw(-1.57);
            cat.setAct(ACT.BothPaws);
          },
          onUpdate: syncCurToDom,
        });
        tl.to(cur, {
          y: () => anchorYarn().y + 12,
          duration: 0.34,
          ease: 'power4.in',
          onStart: () => {
            cat.setAct(ACT.Fall);
          },
          onUpdate: syncCurToDom,
          onComplete: () => {
            const p = anchorYarn();
            spawnFxBurst(p.x, p.y + 38, 'quake', 16, true);
            gsap.fromTo(
              canvas,
              { scaleX: 1.32, scaleY: 0.68 },
              { scaleX: 1, scaleY: 1, duration: 0.6, ease: 'elastic.out(1.3, 0.42)' },
            );
            if (rugWrap) {
              gsap.killTweensOf(rugWrap);
              gsap.fromTo(
                rugWrap,
                { x: -7 },
                { x: 0, duration: 0.42, ease: 'elastic.out(1.8, 0.32)', clearProps: 'transform' },
              );
            }
            if (yarn.visible && !yarn.dragging && !yarn.fallingOut) {
              yarn.vy = -15.5;
              yarn.vx = (yarn.x >= p.x ? 1 : -1) * 11;
            }
          },
        });
        tl.to({}, { duration: 0.55 });
      } else if (action === 'stroll') {
        // Real in-app curious desktop walk -> pause & look around -> stretch -> meow + tap marks!
        const leftSpot = Math.max(bounds.minX + 60, home.x - 135);
        const rightSpot = Math.min(bounds.maxX - 60, home.x + 135);
        tl.to(cur, {
          x: leftSpot,
          duration: 0.85,
          ease: 'power1.inOut',
          onStart: () => {
            cat.setTargetYaw(Math.PI);
            cat.setAct(ACT.Walk);
          },
          onUpdate: syncCurToDom,
        });
        tl.call(() => {
          cat.setTargetYaw(-1.57);
          cat.setAct(ACT.Loading); // Curious look around
        });
        tl.to({}, { duration: 0.65 });
        tl.call(() => {
          cat.setAct(ACT.Stretch);
          spawnFxBurst(cur.x, cur.y - 12, 'hearts', 5, false);
        });
        tl.to({}, { duration: 0.9 });
        tl.to(cur, {
          x: rightSpot,
          duration: 1.05,
          ease: 'power1.inOut',
          onStart: () => {
            cat.setTargetYaw(0.0);
            cat.setAct(ACT.Walk);
          },
          onUpdate: syncCurToDom,
        });
        tl.call(() => {
          cat.setTargetYaw(-1.57);
          cat.setAct(ACT.Meow);
          spawnFxBurst(cur.x, cur.y - 18, 'tap', 8, false);
        });
        tl.to({}, { duration: 0.72 });
        tl.to(cur, {
          x: () => anchorYarn().x,
          duration: 0.72,
          ease: 'power2.inOut',
          onStart: () => {
            cat.setTargetYaw(Math.PI);
            cat.setAct(ACT.Walk);
          },
          onUpdate: syncCurToDom,
        });
      } else if (action === 'vanish') {
        // Duskclaw Shadow Teleport!
        tl.call(() => spawnFxBurst(cur.x, cur.y, 'shadow', 14, true));
        tl.to(canvas, { opacity: 0, scale: 0.5, duration: 0.28, ease: 'power2.in' });
        tl.call(() => {
          cur.x = cur.x < w * 0.5 ? w * 0.82 : w * 0.18;
          cur.y = bounds.minY + 140;
          syncCurToDom();
          spawnFxBurst(cur.x, cur.y, 'shadow', 14, true);
        });
        tl.to(canvas, {
          opacity: 1,
          scale: 1,
          duration: 0.36,
          ease: 'back.out(2)',
          onStart: () => {
            cat.setTargetYaw(-1.57);
            cat.triggerTempAct(ACT.BothPaws, 800);
          },
        });
        tl.to({}, { duration: 0.45 });
        tl.to(cur, {
          x: () => anchorYarn().x,
          y: () => anchorYarn().y,
          duration: 0.72,
          ease: 'power2.inOut',
          onStart: () => {
            cat.setTargetYaw(headingFromDelta(home.x - cur.x, home.y - cur.y));
            cat.setAct(ACT.Run);
          },
          onUpdate: syncCurToDom,
        });
      }

      activeSeq = tl;
    };

    // --- SCROLLTRIGGERS ---
    const mm = gsap.matchMedia();

    if (!reducedMotion) {
      if (heroPaw) {
        gsap.to(heroPaw, {
          rotation: -14,
          y: -4,
          duration: 1.6,
          ease: 'sine.inOut',
          yoyo: true,
          repeat: -1,
        });
      }

      gsap.from('[data-hero-stagger]', {
        y: 36,
        rotation: -1,
        duration: 1.0,
        stagger: 0.11,
        ease: 'back.out(1.3)',
        clearProps: 'transform',
      });

      // Desktop Pinned Chapters (>= 1024px) — registered FIRST in exact top-to-bottom DOM order!
      const chapterPins = new Map<string, ScrollTrigger>();
      mm.add('(min-width: 1024px)', () => {
        const heroCopyCol = document.getElementById('hero-copy-col');
        const heroTl = gsap.timeline({
          scrollTrigger: {
            trigger: '#top',
            start: 'top top',
            end: '+=65%',
            pin: true,
            anticipatePin: 1,
            scrub: 0.8,
            onUpdate: (self) => {
              if (!self.isActive || isNavJumping) return;
              if (self.progress >= 0.22 && !heroExited) {
                runHeroExit();
              } else if (self.progress < 0.12 && heroExited) {
                runHeroReturn();
              }
            },
            onEnterBack: () => {
              if (!isNavJumping) runHeroReturn();
            },
          },
        });
        if (heroTl.scrollTrigger) chapterPins.set('#top', heroTl.scrollTrigger);
        if (heroCopyCol) heroTl.to(heroCopyCol, { y: -30, opacity: 0.45, ease: 'none' }, 0.2);
        if (heroOval) heroTl.to(heroOval, { rotateX: 74, scale: 0.88, ease: 'none' }, 0.15);

        chapterPins.set(
          '#companions',
          ScrollTrigger.create({
            trigger: '#companions-pin',
            start: 'top top',
            end: '+=200%',
            pin: true,
            anticipatePin: 1,
            onUpdate: (self) => {
              if (!self.isActive || isNavJumping) return;
              const targetStep =
                self.progress < 0.25 ? 0 : self.progress < 0.5 ? 1 : self.progress < 0.75 ? 2 : 3;
              goToFeatureStep(targetStep);
            },
            onLeave: () => restoreFeatureCards(),
            onLeaveBack: () => {
              currentFeatureStep = -1;
              restoreFeatureCards();
            },
          }),
        );

        chapterPins.set(
          '#yarn-stage',
          ScrollTrigger.create({
            trigger: '#yarn-stage',
            start: 'top top',
            end: '+=70%',
            pin: true,
            anticipatePin: 1,
            onEnter: () => runYarnDrop(),
            onLeave: () => releaseYarnOffscreen(),
            onLeaveBack: () => releaseYarnOffscreen(),
            onEnterBack: () => {
              if (isNavJumping) return;
              activeChapter = 'yarn';
              setActiveChapterDot('yarn');
              stopActiveSeq();
              currentAnchor = anchorYarn;
              placeYarnOnRug();
            },
          }),
        );

        chapterPins.set(
          '#studio',
          ScrollTrigger.create({
            trigger: '#studio',
            start: 'top top',
            end: '+=160%',
            pin: true,
            anticipatePin: 1,
            onEnter: () => {
              runStudioEntry();
              syncStudioHeader();
            },
            onLeave: () => syncStudioHeader(),
            onLeaveBack: () => syncStudioHeader(),
            onEnterBack: () => {
              syncStudioHeader();
              if (isNavJumping) return;
              activeChapter = 'studio';
              setActiveChapterDot('studio');
              stopActiveSeq();
              currentAnchor = anchorStudio;
            },
            onUpdate: (self) => {
              if (!self.isActive || isNavJumping) return;
              syncStudioHeader();
              const slideIdx = self.progress < 0.36 ? 0 : self.progress < 0.7 ? 1 : 2;
              if (slideIdx !== currentStudioSlide) {
                const pushDir = slideIdx > currentStudioSlide ? 1 : -1;
                activateStudioSlide(slideIdx, true, pushDir);
                cat.triggerTempAct(pushDir > 0 ? ACT.RightPaw : ACT.LeftPaw, 720);
              }
            },
          }),
        );

        // Curved Paw Runway between Studio and Install: paws fade in one-by-one + pet hops Note 1 -> 2 -> 3!
        ScrollTrigger.create({
          trigger: '#install-paw-trail',
          start: 'top 78%',
          end: 'bottom 46%',
          onUpdate: (self) => {
            revealRunwayPawsByProgress(self.progress);
            if (!self.isActive || isNavJumping || hiddenForReverse || installEntered) return;
            const step = self.progress < 0.34 ? 0 : self.progress < 0.68 ? 1 : 2;
            goToRunwayStep(step);
          },
        });

        // Early lead-in for Install (starts leaping onto Laptop at top 42% so ZERO popping when pin engages!)
        ScrollTrigger.create({
          trigger: '#install',
          start: 'top 42%',
          onEnter: () => runInstallEntry(),
        });

        chapterPins.set(
          '#install',
          ScrollTrigger.create({
            trigger: '#install',
            start: 'top top',
            end: '+=85%',
            pin: true,
            anticipatePin: 1,
            onEnter: () => runInstallEntry(),
            onEnterBack: () => {
              if (isNavJumping) return;
              activeChapter = 'install';
              setActiveChapterDot('install');
              stopActiveSeq();
              currentAnchor = anchorInstall;
            },
          }),
        );

        // Chapter 6: Pinned centered Open Source / Credits with early lead-in (zero popping!)
        const creditsContent = document.getElementById('credits-content');
        if (creditsContent) {
          gsap.fromTo(
            creditsContent,
            { opacity: 0.25, y: 24 },
            {
              opacity: 1,
              y: 0,
              duration: 0.9,
              ease: 'power3.out',
              scrollTrigger: { trigger: '#open-source', start: 'top 95%', once: true },
            },
          );
        }
        chapterPins.set(
          '#open-source',
          ScrollTrigger.create({
            trigger: '#open-source',
            start: 'top top',
            end: '+=55%',
            pin: true,
            anticipatePin: 1,
            onEnter: () => {
              if (isNavJumping) return;
              activeChapter = 'credits';
              setActiveChapterDot('credits');
              setHostVisible(false);
              releaseYarnOffscreen();
            },
            onLeaveBack: () => {
              if (isNavJumping) return;
              activeChapter = 'install';
              setActiveChapterDot('install');
              currentAnchor = anchorInstall;
            },
          }),
        );
      });

      // Clean single-transition navigation for all internal section links (prevents mid-flight double-tap/step bugs!)
      document.querySelectorAll<HTMLAnchorElement>('a[href^="#"]').forEach((link) => {
        const href = link.getAttribute('href');
        if (!href || href.length < 2) return;
        link.addEventListener('click', (e) => {
          const targetEl = document.querySelector(href);
          if (!targetEl) return;
          e.preventDefault();

          isNavJumping = true;
          hiddenForReverse = false;
          if (reverseSettleTimer) window.clearTimeout(reverseSettleTimer);
          if (navJumpTimer) window.clearTimeout(navJumpTimer);
          stopActiveSeq();
          setHostVisible(false);
          releaseYarnOffscreen();

          const pinSt = chapterPins.get(href);
          const targetY = pinSt
            ? pinSt.start + (href === '#top' ? 0 : 8)
            : targetEl.getBoundingClientRect().top + window.scrollY;

          window.scrollTo({
            top: Math.max(0, targetY),
            behavior: reducedMotion ? 'auto' : 'smooth',
          });

          const finishJump = () => {
            pendingNavFinish = null;
            navJumpTimer = null;
            isNavJumping = false;
            lastScrollY = window.scrollY;
            syncStudioHeader();

            if (href === '#top') {
              runHeroReturn();
            } else if (href === '#companions') {
              currentFeatureStep = -1;
              goToFeatureStep(0);
            } else if (href === '#yarn-stage') {
              yarnEntered = false;
              runYarnDrop();
            } else if (href === '#studio') {
              studioEntered = false;
              runStudioEntry();
            } else if (href === '#install') {
              installEntered = false;
              runInstallEntry();
            } else if (href === '#open-source') {
              activeChapter = 'credits';
              setActiveChapterDot('credits');
              setHostVisible(false);
              releaseYarnOffscreen();
            }
          };

          pendingNavFinish = finishJump;
          navJumpTimer = window.setTimeout(finishJump, reducedMotion ? 40 : 420);
        });
      });

      // Mobile non-pinned triggers (< 1024px)
      mm.add('(max-width: 1023px)', () => {
        ScrollTrigger.create({
          trigger: '#top',
          start: 'top top',
          end: 'bottom 45%',
          onEnterBack: () => runHeroReturn(),
        });
        ScrollTrigger.create({
          trigger: '#companions-pin',
          start: 'top 72%',
          onEnter: () => goToFeatureStep(0),
        });
        ScrollTrigger.create({
          trigger: '#yarn-stage',
          start: 'top 72%',
          onEnter: () => runYarnDrop(),
          onLeave: () => releaseYarnOffscreen(),
        });
        ScrollTrigger.create({
          trigger: '#studio',
          start: 'top 72%',
          onEnter: () => {
            runStudioEntry();
            syncStudioHeader();
          },
        });
        ScrollTrigger.create({
          trigger: '#install-paw-trail',
          start: 'top 84%',
          end: 'bottom 45%',
          onUpdate: (self) => {
            revealRunwayPawsByProgress(self.progress);
            const step = self.progress < 0.34 ? 0 : self.progress < 0.68 ? 1 : 2;
            revealRunwayNote(step);
          },
        });
        ScrollTrigger.create({
          trigger: '#install',
          start: 'top 72%',
          onEnter: () => runInstallEntry(),
        });
        ScrollTrigger.create({
          trigger: '#open-source',
          start: 'top 80%',
          onEnter: () => {
            activeChapter = 'credits';
            setActiveChapterDot('credits');
            setHostVisible(false);
            releaseYarnOffscreen();
          },
        });
      });

      // Early lead-in text/card reveals registered AFTER pins + sorted for zero popping!
      gsap.utils.toArray<HTMLElement>('[data-gsap-reveal]').forEach((el) => {
        gsap.fromTo(
          el,
          { y: 26, opacity: 0 },
          {
            y: 0,
            opacity: 1,
            duration: 0.95,
            ease: 'power3.out',
            clearProps: 'opacity,transform',
            scrollTrigger: { trigger: el, start: 'top 96%', once: true },
          },
        );
      });

      gsap.utils.toArray<HTMLElement>('[data-gsap-card-bounce]').forEach((card) => {
        gsap.fromTo(
          card,
          { y: 30, scale: 0.96, opacity: 0 },
          {
            y: 0,
            scale: 1,
            opacity: 1,
            duration: 0.95,
            ease: 'power3.out',
            clearProps: 'opacity,transform',
            scrollTrigger: { trigger: card, start: 'top 96%', once: true },
          },
        );
      });

      gsap.utils.toArray<HTMLElement>('[data-gsap-stagger-group]').forEach((group) => {
        const children = group.querySelectorAll<HTMLElement>('[data-gsap-stagger-item]');
        if (children.length === 0) return;
        gsap.fromTo(
          children,
          { y: 28, scale: 0.96, opacity: 0 },
          {
            y: 0,
            scale: 1,
            opacity: 1,
            duration: 0.88,
            stagger: 0.08,
            ease: 'power3.out',
            clearProps: 'opacity,transform',
            scrollTrigger: { trigger: group, start: 'top 96%', once: true },
          },
        );
      });

      ScrollTrigger.sort();
      ScrollTrigger.refresh();

      // Ambient real-app desktop life: gentle Zzz only while sleeping, curious reactions when resting!
      window.setInterval(() => {
        if (document.hidden || isAnimating || hiddenForReverse) return;
        if (activeChapter === 'hero' && !heroExited && !heroAwake && !hoveredHeaderTarget) {
          const p = anchorHero();
          spawnFxBurst(p.x + 28, p.y - 52, 'zzz', 2, false);
        }
      }, 2800);

      window.setInterval(() => {
        if (document.hidden || isAnimating || hiddenForReverse) return;
        if (activeChapter === 'yarn' || activeChapter === 'install') {
          const p = currentAnchor();
          const roll = Math.random();
          if (roll < 0.34) {
            cat.triggerTempAct(ACT.Stretch, 1250);
          } else if (roll < 0.68) {
            cat.triggerTempAct(ACT.Meow, 1050);
            spawnFxBurst(p.x + 12, p.y - 24, 'tap', 5, false);
          } else {
            cat.triggerTempAct(ACT.RightPaw, 800);
            spawnFxBurst(p.x, p.y - 18, 'hearts', 4, false);
          }
        }
      }, 6800);

      // 60 FPS Ticker: Yarn physics with fall-out exit + pet hit cooldown + zero-lag anchor sync
      gsap.ticker.add(() => {
        if (yarn.visible && !yarn.dragging) {
          const bounds = getYarnBounds();

          if (yarn.fallingOut) {
            // Smoothly fall straight off the bottom of the screen and fade out (NO invisible floor!)
            yarn.vy += 0.72;
            yarn.x += yarn.vx;
            yarn.y += yarn.vy;
            yarn.rot += yarn.vx * 1.4;
            if (yarn.y > window.innerHeight - 110) {
              yarn.alpha = Math.max(0, yarn.alpha - 0.085);
            }
            if (yarn.y > window.innerHeight + 90 || yarn.alpha <= 0.01) {
              yarn.visible = false;
              yarn.fallingOut = false;
              yarn.alpha = 0;
              yarn.vx = 0;
              yarn.vy = 0;
            }
            syncYarnDom();
          } else if (Math.abs(yarn.vx) > 0.08 || Math.abs(yarn.vy) > 0.08 || yarn.y < bounds.floorY - 0.5) {
            yarn.vy += 0.48;
            yarn.x += yarn.vx;
            yarn.y += yarn.vy;
            yarn.rot += yarn.vx * 1.4;

            if (yarn.y >= bounds.floorY) {
              yarn.y = bounds.floorY;
              yarn.vy = Math.abs(yarn.vy) > 2.2 ? -yarn.vy * 0.62 : 0;
              yarn.vx *= 0.94;
            }
            if (yarn.x < bounds.minX) {
              yarn.x = bounds.minX;
              yarn.vx = Math.abs(yarn.vx) * 0.78;
            } else if (yarn.x > bounds.maxX) {
              yarn.x = bounds.maxX;
              yarn.vx = -Math.abs(yarn.vx) * 0.78;
            }
            if (yarn.y < bounds.minY) {
              yarn.y = bounds.minY;
              yarn.vy = Math.abs(yarn.vy) * 0.65;
            }

            // Pet bat with strict 850ms cooldown + velocity cap (prevents wild multi-hit bug!)
            const now = performance.now();
            if (
              activeChapter === 'yarn' &&
              !isAnimating &&
              now - yarn.lastPetHitMs > PET_HIT_COOLDOWN_MS
            ) {
              const dBall = Math.hypot(yarn.x - cur.x, yarn.y - cur.y);
              if (dBall < 86 && Math.abs(yarn.vx) > 1.5) {
                yarn.lastPetHitMs = now;
                yarn.vx = Math.max(-MAX_BALL_VEL, Math.min(MAX_BALL_VEL, -yarn.vx * 1.02));
                yarn.vy = -10;
                cat.triggerTempAct(ACT.BothPaws, 750);
                spawnFxBurst(yarn.x, yarn.y, 'stars', 6, false);
              }
            }
            syncYarnDom();
          }
        }

        syncAnchorNow();
      });
    }

    // --- DIRECT UI INTERACTIONS ---
    featureItems.forEach((item, idx) => {
      item.addEventListener('pointerenter', () => {
        if (isAnimating) return;
        setActiveFeature(idx);
        cat.triggerTempAct(idx === 1 ? ACT.RightPaw : ACT.LeftPaw, 680);
      });
      item.addEventListener('pointerleave', () => {
        if (!isAnimating && currentFeatureStep === 3) setActiveFeature(null);
      });
    });

    const handlePetClick = () => {
      const p = currentAnchor();
      if (activeChapter === 'hero' && !heroExited) {
        cat.clearTempAct();
        if (!heroAwake) {
          heroAwake = true;
          cat.triggerTempAct(ACT.Wake, 950);
          spawnFxBurst(p.x, p.y - 24, 'hearts', 8, false);
          spawnFxBurst(p.x, p.y - 10, 'stars', 6, false);
        } else {
          const reactions: Array<{ act: number; fx: FxKind }> = [
            { act: ACT.Purr, fx: 'hearts' },
            { act: ACT.Meow, fx: 'tap' },
            { act: ACT.Stretch, fx: 'stars' },
            { act: ACT.BothPaws, fx: 'stars' },
            { act: ACT.Roll, fx: 'hearts' },
          ];
          const pick = reactions[heroReactionIdx % reactions.length];
          heroReactionIdx += 1;
          cat.triggerTempAct(pick.act, 1200);
          spawnFxBurst(p.x, p.y - 20, pick.fx, 8, false);
        }
        if (!reducedMotion && !isAnimating) {
          gsap.killTweensOf(canvas);
          gsap.fromTo(
            canvas,
            { y: 0, scaleY: 0.92 },
            { y: -16, scaleY: 1.05, duration: 0.18, yoyo: true, repeat: 1, ease: 'power2.out', clearProps: 'transform' },
          );
        }
        return;
      }

      cat.clearTempAct();
      spawnFxBurst(p.x, p.y - 16, 'hearts', 7, false);
      cat.triggerTempAct(ACT.Purr, 1300);
    };
    hitbox?.addEventListener('click', handlePetClick);

    demoButtons.forEach((btn) => {
      btn.addEventListener('click', () => {
        const action = btn.dataset.demoAction;
        if (!action) return;
        if (action !== 'yarn') {
          demoButtons.forEach((b) => {
            if (b.dataset.demoAction !== 'yarn') {
              b.setAttribute('aria-pressed', b === btn ? 'true' : 'false');
            }
          });
        }
        runExaggeratedTrick(action);
      });
    });

    studioDots.forEach((dot, idx) => {
      dot.addEventListener('click', () => {
        const pushDir = idx >= currentStudioSlide ? 1 : -1;
        activateStudioSlide(idx, true, pushDir);
        cat.triggerTempAct(pushDir > 0 ? ACT.RightPaw : ACT.LeftPaw, 750);
      });
    });
    studioPrevBtn?.addEventListener('click', () => {
      activateStudioSlide(currentStudioSlide - 1, true, -1);
      cat.triggerTempAct(ACT.LeftPaw, 750);
    });
    studioNextBtn?.addEventListener('click', () => {
      activateStudioSlide(currentStudioSlide + 1, true, 1);
      cat.triggerTempAct(ACT.RightPaw, 750);
    });

    // OS tabs: pet jumps joyfully right on the laptop!
    document.querySelectorAll<HTMLButtonElement>('[data-install-tab]').forEach((tab, idx) => {
      tab.addEventListener('click', () => triggerLaptopTabJump(idx));
    });

    let thanksTimer: number | null = null;
    document.querySelectorAll<HTMLElement>('[data-install-action]').forEach((el) => {
      el.addEventListener('click', () => {
        const a = anchorInstall();
        spawnFxBurst(a.x, a.y + 10, 'hearts', 14, true);
        cat.triggerTempAct(ACT.Purr, 1800);
        if (!reducedMotion) {
          gsap.fromTo(
            canvas,
            { y: 0, scaleY: 0.9 },
            { y: -24, scaleY: 1.08, duration: 0.2, yoyo: true, repeat: 3, ease: 'power2.out', clearProps: 'transform' },
          );
        }
        if (installThanks) {
          installThanks.style.opacity = '1';
          if (thanksTimer) window.clearTimeout(thanksTimer);
          thanksTimer = window.setTimeout(() => {
            installThanks.style.opacity = '0';
          }, 3600);
        }
      });
    });

    // --- FOOTER SECRET EASTER EGG ---
    const secretPawsBtn = document.getElementById('footer-secret-paws');
    const secretHint = document.getElementById('footer-secret-hint');
    if (secretPawsBtn) {
      let secretTaps = 0;
      secretPawsBtn.addEventListener('click', () => {
        secretTaps += 1;
        const r = secretPawsBtn.getBoundingClientRect();
        const originX = r.left + r.width * 0.5;
        const originY = r.top;

        yarn.secretMode = true;
        yarn.x = originX;
        yarn.y = Math.min(getYarnBounds().floorY - 12, originY - 16);
        yarn.vx = (secretTaps % 2 === 0 ? -1 : 1) * Math.min(14, 9 + secretTaps);
        yarn.vy = -14;
        revealYarnSmooth();
        spawnFxBurst(originX, originY, 'stars', 8, false);

        if (secretTaps === 5) {
          hiddenForReverse = false;
          setHostVisible(true);
          stopActiveSeq();
          isAnimating = true;
          const surpriseAnchor: AnchorFn = () => {
            const fr = secretPawsBtn.getBoundingClientRect();
            return {
              x: Math.min(window.innerWidth - 130, fr.left + 140),
              y: fr.top - 52,
              scale: 1.55,
              act: ACT.Play,
              yaw: -1.57,
            };
          };
          currentAnchor = surpriseAnchor;
          const dest = surpriseAnchor();
          cur.x = dest.x;
          cur.y = window.innerHeight + 140;
          cur.scale = dest.scale;
          syncCurToDom();

          if (secretHint) {
            secretHint.textContent = 'You found the secret companion! Keep tossing the ball.';
          }

          if (!reducedMotion) {
            activeSeq = gsap.timeline({
              onComplete: () => {
                isAnimating = false;
                activeSeq = null;
                spawnFxBurst(dest.x, dest.y, 'hearts', 14, true);
                cat.triggerTempAct(ACT.Roll, 1600);
              },
            });
            activeSeq.to(cur, {
              y: dest.y,
              duration: 0.58,
              ease: 'back.out(1.8)',
              onStart: () => {
                cat.setTargetYaw(-1.57);
                cat.setAct(ACT.BothPaws);
              },
              onUpdate: syncCurToDom,
            });
          } else {
            snapToAnchor(surpriseAnchor);
          }
        }
      });
    }

    window.addEventListener(
      'resize',
      () => {
        if (yarn.visible && !yarn.fallingOut) {
          const bounds = getYarnBounds();
          yarn.x = Math.max(bounds.minX, Math.min(bounds.maxX, yarn.x));
          yarn.y = Math.max(bounds.minY, Math.min(bounds.floorY, yarn.y));
          syncYarnDom();
        }
        ScrollTrigger.refresh();
      },
      { passive: true },
    );

    if (document.fonts?.ready) {
      void document.fonts.ready.then(() => ScrollTrigger.refresh());
    } else {
      window.setTimeout(() => ScrollTrigger.refresh(), 250);
    }
  } catch (err) {
    if (statusBadge) {
      statusBadge.textContent =
        err instanceof Error ? `WebGL2 unavailable: ${err.message}` : 'WebGL2 unavailable';
    }
  }
}
