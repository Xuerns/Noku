if (!Object.hasOwn(HTMLElement.prototype, "popover")) {
  import("https://unpkg.com/@oddbird/popover-polyfill@latest/dist/popover.min.js").catch(() => {});
}

const STORAGE_KEY = "noku-color-scheme";
const darkQuery = window.matchMedia("(prefers-color-scheme: dark)");

function getColorSchemeMeta() {
  return document.querySelector('meta[name="color-scheme"]');
}

function readStoredTheme() {
  try {
    const val = localStorage.getItem(STORAGE_KEY);
    if (val === "light" || val === "dark") {
      return val;
    }
  } catch {}
  return "system";
}

function writeStoredTheme(mode) {
  try {
    if (mode === "light" || mode === "dark") {
      localStorage.setItem(STORAGE_KEY, mode);
    } else {
      localStorage.removeItem(STORAGE_KEY);
    }
  } catch {}
}

function applyTheme(mode, persist = true) {
  const meta = getColorSchemeMeta();
  if (meta) {
    meta.setAttribute("content", mode === "system" ? "light dark" : mode);
  }
  if (persist) {
    writeStoredTheme(mode);
  }
  syncThemeControls(mode);
}

function syncThemeControls(mode) {
  const themeButtons = document.querySelectorAll("[data-theme]");
  themeButtons.forEach((btn) => {
    btn.setAttribute("aria-checked", String(btn.dataset.theme === mode));
  });

  const desc = document.getElementById("theme-status-desc");
  if (!desc) {
    return;
  }
  if (mode === "system") {
    const resolved = darkQuery.matches ? "dark" : "light";
    desc.textContent = `Following system (${resolved})`;
  } else if (mode === "dark") {
    desc.textContent = "Pinned to dark";
  } else {
    desc.textContent = "Pinned to light";
  }
}

function initTheme() {
  syncThemeControls(readStoredTheme());

  document.querySelectorAll("[data-theme]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const mode = btn.dataset.theme;
      if (mode === "system" || mode === "light" || mode === "dark") {
        applyTheme(mode, true);
      }
    });
  });

  darkQuery.addEventListener("change", () => {
    syncThemeControls(readStoredTheme());
  });

  window.addEventListener("storage", (event) => {
    if (event.key === STORAGE_KEY) {
      applyTheme(readStoredTheme(), false);
    }
  });
}

function initResponsiveNavbar() {
  const header = document.getElementById("site-header");
  const inner = header?.querySelector(".header-inner");
  const menu = document.getElementById("site-menu");
  if (!header || !inner || !menu) {
    return;
  }

  let lastCollapsedWidth = 0;

  function measure(force = false) {
    const currentlyWide = header.classList.contains("is-wide");
    const headerWidth = header.clientWidth;

    if (!currentlyWide && !force && headerWidth <= lastCollapsedWidth) {
      return;
    }

    const wasOpen = !currentlyWide && menu.matches(":popover-open");
    header.classList.add("is-measuring");
    menu.removeAttribute("popover");
    header.classList.add("is-wide");

    const fits = inner.scrollWidth <= inner.clientWidth;

    if (fits) {
      header.classList.add("is-wide");
      menu.removeAttribute("popover");
      lastCollapsedWidth = 0;
    } else {
      header.classList.remove("is-wide");
      menu.setAttribute("popover", "auto");
      lastCollapsedWidth = headerWidth;
      if (wasOpen && typeof menu.showPopover === "function") {
        try {
          menu.showPopover();
        } catch {}
      }
    }

    requestAnimationFrame(() => {
      header.classList.remove("is-measuring");
    });
  }

  const observer = new ResizeObserver(() => {
    measure(false);
  });
  observer.observe(header);
  observer.observe(menu);
  measure(true);

  const navLinks = Array.from(menu.querySelectorAll('a[href^="#"]'));
  navLinks.forEach((link) => {
    link.addEventListener("click", () => {
      navLinks.forEach((item) => item.removeAttribute("aria-current"));
      link.setAttribute("aria-current", "page");
      if (!header.classList.contains("is-wide") && typeof menu.hidePopover === "function") {
        try {
          if (menu.matches(":popover-open")) {
            menu.hidePopover();
          }
        } catch {}
      }
    });
  });
}

function formatTime(totalSeconds) {
  const safe = Math.max(0, Math.floor(totalSeconds));
  const mins = String(Math.floor(safe / 60));
  const secs = String(safe % 60).padStart(2, "0");
  return `${mins}:${secs}`;
}

function initDockPlayground() {
  const dock = document.getElementById("noku-dock");
  const compactView = document.getElementById("dock-compact-view");
  const expandedView = document.getElementById("dock-expanded-view");
  const compactExpandBtn = document.getElementById("compact-expand-btn");
  const compactStatusText = document.getElementById("compact-status-text");
  const compactThumbImg = document.getElementById("compact-thumb-img");
  const compactTimeEl = document.getElementById("compact-time");
  const compactEqIcon = document.getElementById("compact-eq-icon");
  const compactPauseIcon = document.getElementById("compact-pause-icon");
  const settingsStyleDesc = document.getElementById("settings-style-desc");
  const dynamicWidthDesc = document.getElementById("dynamic-width-desc");
  const dynamicWidthToggle = document.getElementById("dynamic-width-toggle");
  const dynamicWidthState = document.getElementById("dynamic-width-state");
  const autostartToggle = document.getElementById("autostart-toggle");
  const autostartState = document.getElementById("autostart-state");
  const autostartDesc = document.getElementById("autostart-desc");
  const settingsCollapseBtn = document.getElementById("settings-collapse-btn");
  const stage = document.getElementById("desktop-stage");
  const stageReadout = document.getElementById("stage-readout");
  if (!dock || !compactView || !expandedView || !stage) {
    return;
  }

  let dockStyle = "notch";
  let dockExpanded = true;

  function updateStageReadout() {
    if (!stageReadout) {
      return;
    }
    const styleLabel = dockStyle === "notch" ? "Flush Notch" : "Floating Capsule";
    const stateLabel = dockExpanded ? "Expanded" : "Collapsed";
    stageReadout.textContent = `Mode: ${styleLabel} - ${stateLabel}`;
  }

  function setDockStyle(nextStyle) {
    dockStyle = nextStyle;
    dock.dataset.style = nextStyle;
    document.querySelectorAll("[data-dock-style]").forEach((btn) => {
      btn.setAttribute("aria-checked", String(btn.dataset.dockStyle === nextStyle));
    });
    document.querySelectorAll("[data-settings-style]").forEach((btn) => {
      btn.setAttribute("aria-checked", String(btn.dataset.settingsStyle === nextStyle));
    });
    if (settingsStyleDesc) {
      settingsStyleDesc.textContent =
        nextStyle === "capsule"
          ? "Floating capsule detached from top edge"
          : "Attached notch flush with top screen edge";
    }
    if (dynamicWidthDesc) {
      dynamicWidthDesc.textContent = `Adapt collapsed ${nextStyle} width to fit active content`;
    }
    updateStageReadout();
  }

  function setDockExpanded(expanded) {
    dockExpanded = expanded;
    dock.dataset.expanded = String(expanded);
    compactView.hidden = expanded;
    expandedView.hidden = !expanded;
    document.querySelectorAll("[data-dock-state]").forEach((btn) => {
      const want = expanded ? "expanded" : "collapsed";
      btn.setAttribute("aria-checked", String(btn.dataset.dockState === want));
    });
    updateStageReadout();
  }

  document.querySelectorAll("[data-dock-style]").forEach((btn) => {
    btn.addEventListener("click", () => {
      setDockStyle(btn.dataset.dockStyle || "notch");
    });
  });

  document.querySelectorAll("[data-settings-style]").forEach((btn) => {
    btn.addEventListener("click", () => {
      setDockStyle(btn.dataset.settingsStyle || "notch");
    });
  });

  document.querySelectorAll("[data-dock-state]").forEach((btn) => {
    btn.addEventListener("click", () => {
      setDockExpanded(btn.dataset.dockState === "expanded");
    });
  });

  compactExpandBtn?.addEventListener("click", () => {
    setDockExpanded(true);
  });

  settingsCollapseBtn?.addEventListener("click", () => {
    setDockExpanded(false);
  });

  dynamicWidthToggle?.addEventListener("change", () => {
    if (dynamicWidthState) {
      dynamicWidthState.textContent = dynamicWidthToggle.checked ? "On" : "Off";
    }
  });

  autostartToggle?.addEventListener("change", () => {
    const enabled = autostartToggle.checked;
    if (autostartState) {
      autostartState.textContent = enabled ? "On" : "Off";
    }
    if (autostartDesc) {
      autostartDesc.textContent = enabled
        ? "Starts automatically in the system tray on sign-in"
        : "Manual launch only (runs in system tray, off taskbar)";
    }
  });

  const tabs = Array.from(dock.querySelectorAll('[role="tab"]'));
  const panels = Array.from(dock.querySelectorAll('[role="tabpanel"]'));

  function selectTab(tabId, focusTab = false) {
    dock.dataset.tab = tabId;
    tabs.forEach((tab) => {
      const selected = tab.dataset.tab === tabId;
      tab.setAttribute("aria-selected", String(selected));
      tab.setAttribute("tabindex", selected ? "0" : "-1");
      if (selected && focusTab) {
        tab.focus();
      }
    });

    panels.forEach((panel) => {
      panel.hidden = panel.id !== `panel-${tabId}`;
    });
  }

  tabs.forEach((tab, index) => {
    tab.addEventListener("click", () => {
      selectTab(tab.dataset.tab || "media", false);
    });

    tab.addEventListener("keydown", (event) => {
      if (event.key === "ArrowRight") {
        event.preventDefault();
        const next = tabs[(index + 1) % tabs.length];
        selectTab(next.dataset.tab || "media", true);
      } else if (event.key === "ArrowLeft") {
        event.preventDefault();
        const prev = tabs[(index - 1 + tabs.length) % tabs.length];
        selectTab(prev.dataset.tab || "media", true);
      } else if (event.key === "Home") {
        event.preventDefault();
        selectTab(tabs[0].dataset.tab || "media", true);
      } else if (event.key === "End") {
        event.preventDefault();
        selectTab(tabs[tabs.length - 1].dataset.tab || "media", true);
      }
    });
  });

  function updateClock() {
    const now = new Date();
    const timeStr = now.toLocaleTimeString([], {
      hour: "2-digit",
      minute: "2-digit",
      hour12: false,
    });
    const dateStr = now.toLocaleDateString("en-US", {
      weekday: "short",
      month: "short",
      day: "numeric",
    });
    const timeEl = document.getElementById("dock-time");
    const dateEl = document.getElementById("dock-date");
    if (timeEl) timeEl.textContent = timeStr;
    if (dateEl) dateEl.textContent = dateStr;
  }

  updateClock();
  window.setInterval(updateClock, 15000);

  const tracks = [
    {
      title: "Midnight Signal",
      artist: "Noku FM",
      source: "Spotify",
      duration: 214,
      elapsed: 118,
      mascot: "./assets/mascot-peek-happy.webp",
      lyrics: [
        "Soft static hums along the top bezel",
        "Every track stays one glance away",
        "Zero clutter on the Windows bar",
      ],
    },
    {
      title: "Glass Desk Rain",
      artist: "Mono Transit",
      source: "Brave",
      duration: 188,
      elapsed: 64,
      mascot: "./assets/mascot-idea.webp",
      lyrics: [
        "Raindrops tap across the studio pane",
        "Switch formats locally without leaving focus",
        "Quiet tools for long late-night builds",
      ],
    },
    {
      title: "Standby Lullaby",
      artist: "Noku Companion",
      source: "Windows Media",
      duration: 162,
      elapsed: 32,
      mascot: "./assets/mascot-sleeping.webp",
      lyrics: [
        "Resting gently in the system tray",
        "Low battery warning when unplugged",
        "Wake on hover whenever you return",
      ],
    },
  ];

  let trackIndex = 0;
  let isPlaying = false;
  let currentElapsed = tracks[0].elapsed;
  let playTimer = null;

  const mediaSourceEl = document.getElementById("media-source");
  const mediaTitleEl = document.getElementById("media-title");
  const mediaArtistEl = document.getElementById("media-artist");
  const mediaArtImg = document.getElementById("media-art-img");
  const mediaRange = document.getElementById("media-range");
  const mediaElapsedEl = document.getElementById("media-elapsed");
  const mediaDurationEl = document.getElementById("media-duration");
  const mediaPlayBtn = document.getElementById("media-play-btn");
  const mediaPlayIcon = document.getElementById("media-play-icon");
  const mediaPrevBtn = document.getElementById("media-prev-btn");
  const mediaNextBtn = document.getElementById("media-next-btn");
  const mediaLyricsBtn = document.getElementById("media-lyrics-btn");
  const mediaLyricsBox = document.getElementById("media-lyrics-box");
  const lyricRows = Array.from(document.querySelectorAll("[data-lyric-idx]"));

  function renderMedia() {
    const track = tracks[trackIndex];
    const progressPct = Math.min(100, Math.max(0, (currentElapsed / Math.max(track.duration, 1)) * 100));
    if (mediaSourceEl) {
      mediaSourceEl.textContent = isPlaying ? track.source : `${track.source} · Paused`;
    }
    if (mediaTitleEl) mediaTitleEl.textContent = track.title;
    if (mediaArtistEl) mediaArtistEl.textContent = track.artist;
    if (mediaArtImg) mediaArtImg.setAttribute("href", track.mascot);
    if (compactThumbImg) compactThumbImg.src = track.mascot;
    if (mediaRange) {
      mediaRange.max = String(track.duration);
      mediaRange.value = String(currentElapsed);
      mediaRange.style.setProperty("--slider-progress", `${progressPct}%`);
      mediaRange.dataset.paused = String(!isPlaying);
    }
    if (mediaElapsedEl) mediaElapsedEl.textContent = formatTime(currentElapsed);
    if (mediaDurationEl) mediaDurationEl.textContent = formatTime(track.duration);
    if (compactStatusText) compactStatusText.textContent = track.title;
    if (compactTimeEl) compactTimeEl.textContent = formatTime(currentElapsed);
    if (compactEqIcon) compactEqIcon.hidden = !isPlaying;
    if (compactPauseIcon) compactPauseIcon.hidden = isPlaying;

    const activeLyric = Math.min(
      track.lyrics.length - 1,
      Math.floor((currentElapsed / Math.max(track.duration, 1)) * track.lyrics.length)
    );
    lyricRows.forEach((row, idx) => {
      row.textContent = track.lyrics[idx] || "";
      row.classList.toggle("is-active", idx === activeLyric);
    });

    if (mediaPlayBtn) {
      mediaPlayBtn.setAttribute("aria-pressed", String(isPlaying));
      mediaPlayBtn.setAttribute("aria-label", isPlaying ? "Pause track" : "Play track");
    }
    if (mediaPlayIcon) {
      mediaPlayIcon.innerHTML = isPlaying
        ? '<rect x="6.5" y="5" width="3.8" height="14" rx="1.4"></rect><rect x="13.7" y="5" width="3.8" height="14" rx="1.4"></rect>'
        : '<path d="M7.5 5.95a1.25 1.25 0 0 1 1.92-1.05l9.4 6.05a1.25 1.25 0 0 1 0 2.1l-9.4 6.05A1.25 1.25 0 0 1 7.5 18.05V5.95Z"></path>';
    }
  }

  function stopPlaybackTimer() {
    if (playTimer !== null) {
      window.clearInterval(playTimer);
      playTimer = null;
    }
  }

  function setPlaying(nextPlaying) {
    isPlaying = nextPlaying;
    stopPlaybackTimer();
    if (isPlaying) {
      playTimer = window.setInterval(() => {
        const track = tracks[trackIndex];
        currentElapsed += 1;
        if (currentElapsed >= track.duration) {
          trackIndex = (trackIndex + 1) % tracks.length;
          currentElapsed = 0;
        }
        renderMedia();
      }, 1000);
    }
    renderMedia();
  }

  mediaPlayBtn?.addEventListener("click", () => {
    setPlaying(!isPlaying);
  });

  mediaPrevBtn?.addEventListener("click", () => {
    trackIndex = (trackIndex - 1 + tracks.length) % tracks.length;
    currentElapsed = 0;
    renderMedia();
  });

  mediaNextBtn?.addEventListener("click", () => {
    trackIndex = (trackIndex + 1) % tracks.length;
    currentElapsed = 0;
    renderMedia();
  });

  mediaRange?.addEventListener("input", () => {
    currentElapsed = Number(mediaRange.value);
    renderMedia();
  });

  mediaLyricsBtn?.addEventListener("click", () => {
    if (!mediaLyricsBox) {
      return;
    }
    const nextVisible = mediaLyricsBox.hidden;
    mediaLyricsBox.hidden = !nextVisible;
    mediaLyricsBtn.setAttribute("aria-pressed", String(nextVisible));
  });

  renderMedia();

  let selectedFormat = "webp";
  let selectedResize = "original";
  const formatSizes = {
    webp: { original: "410 KB", 1920: "290 KB", 1280: "165 KB" },
    avif: { original: "285 KB", 1920: "198 KB", 1280: "112 KB" },
    png: { original: "2.9 MB", 1920: "1.9 MB", 1280: "980 KB" },
    jpg: { original: "560 KB", 1920: "390 KB", 1280: "220 KB" },
    ico: { original: "48 KB (256x256)", 1920: "48 KB (256x256)", 1280: "48 KB (256x256)" },
  };

  const convertEstimate = document.getElementById("convert-estimate");
  const convertResult = document.getElementById("convert-result");
  const convertMascot = document.getElementById("convert-mascot");
  const convertRunBtn = document.getElementById("convert-run-btn");

  function updateConvertEstimate() {
    const est = formatSizes[selectedFormat]?.[selectedResize] || "410 KB";
    if (convertEstimate) {
      convertEstimate.textContent = `Estimated output: ${est} (${selectedFormat.toUpperCase()})`;
    }
    if (convertResult) {
      convertResult.textContent = "Ready to convert locally in parallel.";
    }
    if (convertMascot) {
      convertMascot.src = "./assets/mascot-idea.webp";
    }
  }

  document.querySelectorAll("[data-format]").forEach((btn) => {
    btn.addEventListener("click", () => {
      selectedFormat = btn.dataset.format || "webp";
      document.querySelectorAll("[data-format]").forEach((item) => {
        item.setAttribute("aria-checked", String(item === btn));
      });
      updateConvertEstimate();
    });
  });

  document.querySelectorAll("[data-resize]").forEach((btn) => {
    btn.addEventListener("click", () => {
      selectedResize = btn.dataset.resize || "original";
      document.querySelectorAll("[data-resize]").forEach((item) => {
        item.setAttribute("aria-checked", String(item === btn));
      });
      updateConvertEstimate();
    });
  });

  convertRunBtn?.addEventListener("click", () => {
    const est = formatSizes[selectedFormat]?.[selectedResize] || "410 KB";
    if (convertResult) {
      convertResult.textContent = `Saved studio-banner.${selectedFormat} (${est}) in 38 ms.`;
    }
    if (convertMascot) {
      convertMascot.src = "./assets/mascot-cheering.webp";
    }
  });

  const clipItems = Array.from(document.querySelectorAll(".clip-item"));
  const clipPauseBtn = document.getElementById("clip-pause-btn");

  document.querySelectorAll("[data-clip-filter]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const filter = btn.dataset.clipFilter || "all";
      document.querySelectorAll("[data-clip-filter]").forEach((item) => {
        item.setAttribute("aria-checked", String(item === btn));
      });
      clipItems.forEach((item) => {
        const li = item.closest("li");
        if (!li) return;
        li.hidden = filter !== "all" && item.dataset.clipType !== filter;
      });
    });
  });

  clipPauseBtn?.addEventListener("click", () => {
    const paused = clipPauseBtn.getAttribute("aria-pressed") === "true";
    clipPauseBtn.setAttribute("aria-pressed", String(!paused));
    clipPauseBtn.textContent = !paused ? "Paused" : "Pause";
  });

  clipItems.forEach((item) => {
    item.addEventListener("click", () => {
      const text = item.dataset.clipCopy || "";
      if (navigator.clipboard && text) {
        navigator.clipboard.writeText(text).catch(() => {});
      }
      const badge = item.querySelector(".clip-feedback");
      if (badge) {
        badge.textContent = "Copied";
        window.setTimeout(() => {
          badge.textContent = "Copy";
        }, 1200);
      }
    });
  });

  let activeWallpaper = "slate";
  let activeWallpaperName = "Matte Slate";
  let activeWallpaperFit = "Fill";
  const wpStatus = document.getElementById("wp-status");

  function updateWallpaperStatus() {
    stage.dataset.wallpaper = activeWallpaper;
    if (wpStatus) {
      wpStatus.textContent = `Active: ${activeWallpaperName} (${activeWallpaperFit})`;
    }
  }

  document.querySelectorAll("[data-wp]").forEach((tile) => {
    tile.addEventListener("click", () => {
      activeWallpaper = tile.dataset.wp || "slate";
      activeWallpaperName = tile.querySelector(".wp-name")?.textContent || "Matte Slate";
      document.querySelectorAll("[data-wp]").forEach((item) => {
        item.setAttribute("aria-checked", String(item === tile));
      });
      updateWallpaperStatus();
    });
  });

  document.querySelectorAll("[data-wp-fit]").forEach((btn) => {
    btn.addEventListener("click", () => {
      activeWallpaperFit = btn.dataset.wpFit || "Fill";
      document.querySelectorAll("[data-wp-fit]").forEach((item) => {
        item.setAttribute("aria-checked", String(item === btn));
      });
      updateWallpaperStatus();
    });
  });
}

function initFaqAccordion() {
  const faqList = document.getElementById("faq-list");
  const toggleAllBtn = document.getElementById("faq-toggle-all");
  if (!faqList || !toggleAllBtn) {
    return;
  }

  function runToggleAll() {
    const expand = toggleAllBtn.getAttribute("aria-expanded") !== "true";
    for (const details of faqList.querySelectorAll(":scope > details")) {
      details.open = expand;
    }
  }

  document.addEventListener(
    "command",
    (event) => {
      if (event.command !== "--toggle-all" || event.target !== faqList) {
        return;
      }
      runToggleAll();
    },
    { capture: true }
  );

  if (!Object.hasOwn(HTMLButtonElement.prototype, "commandForElement")) {
    toggleAllBtn.addEventListener("click", runToggleAll);
  }

  document.addEventListener(
    "toggle",
    (event) => {
      if (!(event.target instanceof HTMLDetailsElement)) {
        return;
      }
      if (!event.target.matches("#faq-list > details")) {
        return;
      }
      const items = faqList.querySelectorAll(":scope > details");
      const allOpen = Array.prototype.every.call(items, (details) => details.open);
      toggleAllBtn.setAttribute("aria-expanded", String(allOpen));
    },
    { capture: true }
  );
}

async function initLatestRelease() {
  try {
    const response = await fetch("https://api.github.com/repos/Xuerns/Noku/releases/latest", {
      headers: { Accept: "application/vnd.github+json" },
    });
    if (!response.ok) {
      return;
    }
    const release = await response.json();
    const assets = Array.isArray(release.assets) ? release.assets : [];
    const exeAsset =
      assets.find((asset) => typeof asset.name === "string" && asset.name.endsWith("-setup.exe")) ||
      assets.find((asset) => typeof asset.name === "string" && asset.name.endsWith(".exe"));

    if (exeAsset && typeof exeAsset.browser_download_url === "string") {
      document.querySelectorAll("[data-download-exe]").forEach((link) => {
        link.setAttribute("href", exeAsset.browser_download_url);
      });
    }

    if (typeof release.html_url === "string") {
      document.querySelectorAll("[data-release-notes]").forEach((link) => {
        link.setAttribute("href", release.html_url);
      });
    }

    if (typeof release.tag_name === "string" && release.tag_name.length > 0) {
      document.querySelectorAll("[data-release-version]").forEach((el) => {
        el.textContent = release.tag_name;
      });
    }
  } catch {}
}

initTheme();
initResponsiveNavbar();
initDockPlayground();
initFaqAccordion();
initLatestRelease();
