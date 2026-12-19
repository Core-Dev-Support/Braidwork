(() => {
  const invoke = (cmd, args = {}) => {
    if (window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke) {
      return window.__TAURI__.core.invoke(cmd, args);
    }
    return Promise.resolve(null);
  };

  const icons = {
    home: '<path d="M3 10.5L12 3l9 7.5V20a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z"/>',
    devices: '<rect x="3" y="4" width="13" height="10" rx="2"/><path d="M8 18h3M18 8h3a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1h-5a1 1 0 0 1-1-1v-4"/>',
    share: '<path d="M17 2l4 4-4 4"/><path d="M3 11v-1a4 4 0 0 1 4-4h14"/><path d="M7 22l-4-4 4-4"/><path d="M21 13v1a4 4 0 0 1-4 4H3"/>',
    family: '<circle cx="9" cy="7" r="3.5"/><path d="M2 20a7 7 0 0 1 14 0"/><circle cx="17" cy="8" r="2.5"/><path d="M15.5 14a5 5 0 0 1 6.5 4.8"/>',
    settings: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.6 1.6 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.6 1.6 0 0 0-1.8-.3 1.6 1.6 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.6 1.6 0 0 0-1-1.5 1.6 1.6 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.6 1.6 0 0 0 .3-1.8 1.6 1.6 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.6 1.6 0 0 0 1.5-1 1.6 1.6 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.6 1.6 0 0 0 1.8.3h.1a1.6 1.6 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.6 1.6 0 0 0 1 1.5 1.6 1.6 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.6 1.6 0 0 0-.3 1.8v.1a1.6 1.6 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.6 1.6 0 0 0-1.5 1z"/>',
    bell: '<path d="M18 8a6 6 0 0 0-12 0c0 7-3 9-3 9h18s-3-2-3-9"/><path d="M13.73 21a2 2 0 0 1-3.46 0"/>',
    plus: '<path d="M12 5v14M5 12h14"/>',
    back: '<path d="M15 18l-6-6 6-6"/>',
    chev: '<path d="M9 18l6-6-6-6"/>',
    wifi: '<path d="M5 12.5a11 11 0 0 1 14 0"/><path d="M8.5 16a6 6 0 0 1 7 0"/><circle cx="12" cy="19" r="1"/>',
    laptop: '<rect x="3" y="4" width="18" height="12" rx="2"/><path d="M2 20h20"/>',
    phone: '<rect x="6" y="2" width="12" height="20" rx="2.5"/><circle cx="12" cy="18" r=".8"/>',
    tablet: '<rect x="4" y="2" width="16" height="20" rx="2.5"/><circle cx="12" cy="18" r=".8"/>',
    clipboard: '<rect x="5" y="4" width="14" height="17" rx="2"/><path d="M9 2h6v4H9z"/>',
    folder: '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
    mirror: '<rect x="2" y="4" width="20" height="13" rx="2"/><path d="M8 21h8M12 17v4"/>',
    shield: '<path d="M12 2l8 3v6c0 5.2-3.4 9.7-8 11-4.6-1.3-8-5.8-8-11V5l8-3z"/>',
    cpu: '<rect x="6" y="6" width="12" height="12" rx="2"/><path d="M9 1v3M15 1v3M9 20v3M15 20v3M1 9h3M1 15h3M20 9h3M20 15h3"/>',
    moon: '<path d="M21 12.8A9 9 0 1 1 11.2 3 7 7 0 0 0 21 12.8z"/>',
    info: '<circle cx="12" cy="12" r="9"/><path d="M12 16v-4M12 8h.01"/>',
    bluetooth: '<path d="M6.5 6.5l11 11L12 23V1l5.5 5.5-11 11"/>',
    hotspot: '<circle cx="12" cy="12" r="2"/><path d="M16.2 7.8a6 6 0 0 1 0 8.4M7.8 16.2a6 6 0 0 1 0-8.4"/>',
    globe: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a15 15 0 0 1 0 18M12 3a15 15 0 0 0 0 18"/>',
    upload: '<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><path d="M17 8l-5-5-5 5M12 3v12"/>',
  };

  const svg = (name, size = 22) =>
    `<svg width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">${icons[name] || icons.info}</svg>`;

  const esc = (s) =>
    String(s ?? "")
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");

  const state = {
    tab: "home",
    sub: null,
    selectedPeerId: null,
    filter: "all",
    mode: "auto",
    bleOn: false,
    softApOn: false,
    theme: localStorage.getItem("bw_theme") || "system",
    snap: {
      device_id: "вычисляется",
      fingerprint: "",
      name: "Braidwork Desktop",
      platform: "Windows",
      lan_port: 0,
      downloads_dir: "",
      core_version: "0.9.60",
      peers: [],
      transfers: [],
      clipboard_history: [],
      notifications: [],
      activity: [],
      stats: { clipboard_count: 0, files_count: 0, bytes_total: 0 },
      clipboard_sync: true,
      desktop_notifications: true,
      problem: "",
    },
  };

  const mqDark = window.matchMedia("(prefers-color-scheme: dark)");
  function applyTheme() {
    const resolved =
      state.theme === "system" ? (mqDark.matches ? "dark" : "light") : state.theme;
    document.documentElement.setAttribute("data-theme", resolved);
  }
  mqDark.addEventListener("change", () => {
    if (state.theme === "system") applyTheme();
  });
  applyTheme();

  let toastTimer = null;
  function showToast(msg) {
    const el = document.getElementById("toast");
    el.textContent = msg;
    el.classList.add("show");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => el.classList.remove("show"), 2200);
  }

  function formatBytes(b) {
    if (!b) return "0 Б";
    if (b < 1024) return `${b} Б`;
    if (b < 1024 * 1024) return `${(b / 1024).toFixed(1)} КБ`;
    if (b < 1024 * 1024 * 1024) return `${(b / 1024 / 1024).toFixed(1)} МБ`;
    return `${(b / 1024 / 1024 / 1024).toFixed(2)} ГБ`;
  }

  function deviceCountText(n) {
    if (n === 0) return "0 устройств рядом";
    if (n === 1) return "1 устройство рядом";
    if (n >= 2 && n <= 4) return `${n} устройства рядом`;
    return `${n} устройств рядом`;
  }

  function peerIcon(kind) {
    if (kind === "phone") return "phone";
    if (kind === "tablet") return "tablet";
    return "laptop";
  }

  function peerKindLabel(kind) {
    if (kind === "phone") return "Смартфон";
    if (kind === "tablet") return "Планшет";
    if (kind === "laptop") return "Компьютер";
    return "Неизвестно";
  }

  function renderNav() {
    const app = document.getElementById("app");
    const nav = document.getElementById("bottom-nav");
    if (state.sub) {
      nav.style.display = "none";
      return;
    }
    nav.style.display = "grid";
    app.classList.toggle("app-dark-nav", state.tab === "share");
    const items = [
      ["home", "Главная", "home"],
      ["devices", "Устройства", "devices"],
      ["share", "Обмен", "share"],
      ["family", "Семья", "family"],
      ["settings", "Настройки", "settings"],
    ];
    nav.innerHTML = items
      .map(
        ([id, label, icon]) =>
          `<button class="nav-item ${state.tab === id ? "active" : ""}" data-tab="${id}">${svg(icon, 22)}<span>${label}</span></button>`
      )
      .join("");
    nav.querySelectorAll("[data-tab]").forEach((btn) => {
      btn.onclick = () => {
        state.tab = btn.dataset.tab;
        state.sub = null;
        render();
      };
    });
  }

  function subHeader(title, subtitle = "") {
    return `
      <div class="sub-header">
        <button class="icon-btn" id="btn-back" aria-label="Назад">${svg("back", 24)}</button>
        <div class="sub-header-text">
          <div class="sub-title">${esc(title)}</div>
          ${subtitle ? `<div class="sub-subtitle">${esc(subtitle)}</div>` : ""}
        </div>
      </div>`;
  }

  function renderHome() {
    const s = state.snap;
    const onlineCount = s.peers.filter((p) => p.connected).length;
    const actHtml =
      s.activity.length === 0
        ? `<div class="card"><div class="empty">
            <div class="empty-title">Пока тихо</div>
            <div class="empty-sub">Откройте Braidwork на телефоне в той же сети Wi-Fi — устройство появится автоматически.</div>
          </div></div>`
        : `<div class="card tight">${s.activity
            .slice(0, 6)
            .map((a, i) => {
              const tone =
                a.kind === "online" ? "tone-green" : a.kind === "clipboard" ? "tone-orange" : a.kind === "file" ? "tone-blue" : a.kind === "notif" ? "tone-purple" : "tone-neutral";
              const icon =
                a.kind === "clipboard" ? "clipboard" : a.kind === "file" ? "folder" : a.kind === "notif" ? "bell" : a.kind === "online" ? "wifi" : "info";
              return `${i > 0 ? '<div class="row-divider"></div>' : ""}
                <div class="row static">
                  <div class="tile sm ${tone}">${svg(icon, 18)}</div>
                  <div class="row-body">
                    <div class="row-title">${esc(a.title)}</div>
                    <div class="row-sub">${esc(a.subtitle)}</div>
                  </div>
                  <div class="row-val">${esc(a.time)}</div>
                </div>`;
            })
            .join("")}</div>`;

    return `
      <div class="top-header">
        <div>
          <div class="screen-title">Моя семья</div>
          <div class="screen-sub">${esc(deviceCountText(s.peers.length))}</div>
        </div>
        <div class="icon-actions">
          <button class="icon-btn" id="hdr-notifs" title="Уведомления">${svg("bell", 22)}</button>
          <button class="icon-btn" id="hdr-pair" title="Подключить устройство">${svg("plus", 24)}</button>
        </div>
      </div>

      <div class="channel-bar">
        ${svg("wifi", 18)}
        <span>Локальная сеть · ${s.lan_port || "—"}</span>
        <span class="muted">•</span>
        <span class="muted">${onlineCount} прямых соединений</span>
      </div>

      <div class="card hero">
        <div class="this-device">
          <div class="tile lg tone-blue">${svg("laptop", 26)}</div>
          <div class="device-info">
            <div class="device-name">${esc(s.name)}</div>
            <div class="device-id-mono">${esc(s.device_id)}</div>
          </div>
          <span class="chip ${onlineCount > 0 ? "online" : "info"}">
            ${onlineCount > 0 ? '<span class="pulse-dot"></span>На связи' : "Готов"}
          </span>
        </div>

        <div class="mode-row">
          ${[
            ["auto", "Авто", "wifi"],
            ["lan", "Только LAN", "laptop"],
            ["ice", "Интернет", "globe"],
          ]
            .map(
              ([id, lbl, ic]) =>
                `<button class="mode-btn ${state.mode === id ? "active" : ""}" data-mode="${id}">${svg(ic, 20)}<span>${lbl}</span></button>`
            )
            .join("")}
        </div>

        <div class="channel-pair">
          <button class="channel-pill ${state.bleOn ? "on" : ""}" id="btn-ble">
            <span class="channel-pill-left">${svg("bluetooth", 18)}<span>BLE-прогрев</span></span>
            <span>${state.bleOn ? "Вкл" : "Выкл"}</span>
          </button>
          <button class="channel-pill ${state.softApOn ? "on" : ""}" id="btn-softap">
            <span class="channel-pill-left">${svg("hotspot", 18)}<span>Точка доступа</span></span>
            <span>${state.softApOn ? "Вкл" : "Выкл"}</span>
          </button>
        </div>
      </div>

      <div class="quick-row">
        <button class="quick-item" data-sub="clipboard"><div class="tile sm tone-orange">${svg("clipboard", 18)}</div><span>Буфер</span></button>
        <button class="quick-item" data-sub="files"><div class="tile sm tone-green">${svg("folder", 18)}</div><span>Файлы</span></button>
        <button class="quick-item" data-sub="notifs"><div class="tile sm tone-purple">${svg("bell", 18)}</div><span>Уведомл.</span></button>
        <button class="quick-item" data-sub="mirror"><div class="tile sm tone-blue">${svg("mirror", 18)}</div><span>Зеркало</span></button>
      </div>

      <div class="group-title">Активность</div>
      ${actHtml}
    `;
  }

  function renderDevices() {
    const s = state.snap;
    const list = s.peers.filter((p) => {
      if (state.filter === "online") return p.connected;
      if (state.filter === "nearby") return !p.connected;
      return true;
    });

    const grid =
      list.length === 0
        ? `<div class="card"><div class="empty">
            <div class="empty-title">Устройств не найдено</div>
            <div class="empty-sub">Убедитесь, что смартфон и ПК в одной сети Wi-Fi и приложение Braidwork запущено.</div>
          </div></div>`
        : `<div class="devices-grid">${list
            .map(
              (p) => `
              <button class="device-card" data-peer="${esc(p.id)}">
                <div class="device-card-top">
                  <div class="tile sm ${p.connected ? "tone-green" : "tone-blue"}">${svg(peerIcon(p.device_kind), 20)}</div>
                  <span class="pulse-dot ${p.connected ? "" : "nearby"}"></span>
                </div>
                <div>
                  <div class="device-card-name">${esc(p.name)}</div>
                  <div class="device-card-status">${p.connected ? "На связи" : "Рядом"} · ${esc(p.platform || "LAN")}</div>
                </div>
              </button>`
            )
            .join("")}</div>`;

    return `
      <div class="top-header">
        <div>
          <div class="screen-title">Устройства семьи</div>
          <div class="screen-sub">${s.peers.filter((p) => p.connected).length} в сети · ${s.peers.length} всего</div>
        </div>
        <button class="icon-btn" id="hdr-pair" title="Подключить по IP">${svg("plus", 24)}</button>
      </div>
      <div class="chips-row">
        ${[
          ["all", "Все"],
          ["online", "На связи"],
          ["nearby", "Рядом"],
        ]
          .map(
            ([id, label]) =>
              `<button class="filter-chip ${state.filter === id ? "active" : ""}" data-filter="${id}">${label}</button>`
          )
          .join("")}
      </div>
      ${s.problem ? `<div class="card"><div class="row-title" style="color:var(--danger)">Ошибка транспорта</div><div class="row-sub">${esc(s.problem)}</div></div>` : ""}
      ${grid}
    `;
  }

  function renderShare() {
    const st = state.snap.stats;
    const activeCount = state.snap.transfers.filter((t) => t.status === "active").length;
    const cProg = Math.min(1, st.clipboard_count / 10);
    const fProg = Math.min(1, st.files_count / 5);
    const qProg = activeCount > 0 ? 0.65 : st.bytes_total > 0 ? 0.2 : 0;

    const ring = (r, color, prog) => {
      const c = 2 * Math.PI * r;
      const off = c * (1 - prog);
      return `<circle cx="120" cy="120" r="${r}" stroke="rgba(255,255,255,0.1)" stroke-width="18" fill="none"/>
              <circle cx="120" cy="120" r="${r}" stroke="${color}" stroke-width="18" stroke-linecap="round" fill="none" stroke-dasharray="${c.toFixed(2)}" stroke-dashoffset="${off.toFixed(2)}"/>`;
    };

    return `
      <div class="top-header">
        <div class="screen-title" style="color:#fff">Обмен</div>
        <button class="icon-btn" id="hdr-pair" title="Подключить">${svg("plus", 24)}</button>
      </div>

      <div class="rings-wrap">
        <svg class="rings-svg" viewBox="0 0 240 240">
          ${ring(96, "#FF6A1F", cProg)}
          ${ring(72, "#9BEA3C", fProg)}
          ${ring(48, "#4FE3F2", qProg)}
        </svg>
        <div class="rings-center">
          <div class="rings-label">Сегодня</div>
          <div class="rings-value">${formatBytes(st.bytes_total)}</div>
        </div>
      </div>

      <div class="rings-legend">
        <span><span class="legend-dot" style="background:#FF6A1F"></span>Буфер: ${st.clipboard_count}</span>
        <span><span class="legend-dot" style="background:#9BEA3C"></span>Файлы: ${st.files_count}</span>
        <span><span class="legend-dot" style="background:#4FE3F2"></span>В очереди: ${activeCount}</span>
      </div>

      <div class="card tight">
        <button class="row" data-sub="clipboard">
          <div class="tile sm tone-orange">${svg("clipboard", 18)}</div>
          <div class="row-body">
            <div class="row-title">Буфер обмена</div>
            <div class="row-sub">${state.snap.clipboard_sync ? "Автосинхронизация включена" : "Выключена"}</div>
          </div>
          <span class="chev">${svg("chev", 18)}</span>
        </button>
        <div class="row-divider"></div>
        <button class="row" data-sub="files">
          <div class="tile sm tone-green">${svg("folder", 18)}</div>
          <div class="row-body">
            <div class="row-title">Файлы и хранилище</div>
            <div class="row-sub">${state.snap.transfers.length} передач · открыть папку загрузок</div>
          </div>
          <span class="chev">${svg("chev", 18)}</span>
        </button>
        <div class="row-divider"></div>
        <button class="row" data-sub="notifs">
          <div class="tile sm tone-purple">${svg("bell", 18)}</div>
          <div class="row-body">
            <div class="row-title">Уведомления</div>
            <div class="row-sub">${state.snap.notifications.length} полученных</div>
          </div>
          <span class="chev">${svg("chev", 18)}</span>
        </button>
        <div class="row-divider"></div>
        <button class="row" data-sub="mirror">
          <div class="tile sm tone-blue">${svg("mirror", 18)}</div>
          <div class="row-body">
            <div class="row-title">Зеркало экрана</div>
            <div class="row-sub">В следующих обновлениях</div>
          </div>
          <span class="chev">${svg("chev", 18)}</span>
        </button>
      </div>
    `;
  }

  function renderFamily() {
    const s = state.snap;
    return `
      <div class="top-header">
        <div>
          <div class="screen-title">Семья</div>
          <div class="screen-sub">${s.peers.length} устройств · без сервера и аккаунта</div>
        </div>
        <button class="icon-btn" id="hdr-pair" title="Добавить устройство">${svg("plus", 24)}</button>
      </div>

      <div class="card hero">
        <div class="this-device">
          <div class="tile lg tone-purple">${svg("family", 26)}</div>
          <div class="device-info">
            <div class="device-name">Локальная семья</div>
            <div class="device-id-mono">${esc(s.fingerprint || s.device_id)}</div>
          </div>
        </div>
      </div>

      <div class="card">
        <div class="empty">
          <div class="empty-title">Как работает доверие</div>
          <div class="empty-sub">Канал между устройствами защищён Noise XX из коробки. Полноценное сопряжение по QR и Gossip-список семьи — следующий шаг по плану.</div>
        </div>
      </div>

      <button class="primary-btn" id="btn-open-pair">${svg("plus", 20)}Подключить устройство</button>
    `;
  }

  function renderSettings() {
    const s = state.snap;
    const themeLabel =
      state.theme === "light" ? "Светлая" : state.theme === "dark" ? "Тёмная" : "Системная";
    return `
      <div class="top-header">
        <div class="screen-title">Настройки</div>
      </div>

      <div class="card tight">
        <button class="row" data-sub="network">
          <div class="tile sm tone-blue">${svg("wifi", 18)}</div>
          <div class="row-body"><div class="row-title">Сеть и соединение</div></div>
          <div class="row-val">Порт ${s.lan_port || "—"}</div>
          <span class="chev">${svg("chev", 18)}</span>
        </button>
        <div class="row-divider"></div>
        <button class="row" data-sub="security">
          <div class="tile sm tone-purple">${svg("shield", 18)}</div>
          <div class="row-body"><div class="row-title">Безопасность и ключи</div></div>
          <div class="row-val">Noise XX</div>
          <span class="chev">${svg("chev", 18)}</span>
        </button>
      </div>

      <div class="group-title">Обмен</div>
      <div class="card tight">
        <button class="row" data-sub="clipboard">
          <div class="tile sm tone-orange">${svg("clipboard", 18)}</div>
          <div class="row-body"><div class="row-title">Буфер обмена</div></div>
          <div class="row-val">${s.clipboard_sync ? "Вкл." : "Выкл."}</div>
          <span class="chev">${svg("chev", 18)}</span>
        </button>
        <div class="row-divider"></div>
        <button class="row" data-sub="files">
          <div class="tile sm tone-green">${svg("folder", 18)}</div>
          <div class="row-body"><div class="row-title">Файлы и хранилище</div></div>
          <div class="row-val">${formatBytes(s.stats.bytes_total)}</div>
          <span class="chev">${svg("chev", 18)}</span>
        </button>
        <div class="row-divider"></div>
        <button class="row" data-sub="notifs">
          <div class="tile sm tone-purple">${svg("bell", 18)}</div>
          <div class="row-body"><div class="row-title">Уведомления</div></div>
          <div class="row-val">${s.desktop_notifications ? "Вкл." : "Выкл."}</div>
          <span class="chev">${svg("chev", 18)}</span>
        </button>
      </div>

      <div class="group-title">Приложение</div>
      <div class="card tight">
        <button class="row" data-sub="appearance">
          <div class="tile sm tone-neutral">${svg("moon", 18)}</div>
          <div class="row-body"><div class="row-title">Внешний вид</div></div>
          <div class="row-val">${themeLabel}</div>
          <span class="chev">${svg("chev", 18)}</span>
        </button>
        <div class="row-divider"></div>
        <button class="row" data-sub="core">
          <div class="tile sm tone-neutral">${svg("cpu", 18)}</div>
          <div class="row-body"><div class="row-title">Ядро и диагностика</div></div>
          <div class="row-val">${esc(s.core_version)}</div>
          <span class="chev">${svg("chev", 18)}</span>
        </button>
        <div class="row-divider"></div>
        <button class="row" data-sub="about">
          <div class="tile sm tone-neutral">${svg("info", 18)}</div>
          <div class="row-body"><div class="row-title">О приложении</div></div>
          <span class="chev">${svg("chev", 18)}</span>
        </button>
      </div>
    `;
  }

  function renderSub() {
    const s = state.snap;
    if (state.sub === "device") {
      const p = s.peers.find((x) => x.id === state.selectedPeerId);
      if (!p) {
        state.sub = null;
        return renderDevices();
      }
      return `
        ${subHeader(p.name, p.connected ? "На связи" : "Рядом, канал не установлен")}
        <div class="card hero">
          <div class="this-device">
            <div class="tile lg ${p.connected ? "tone-green" : "tone-blue"}">${svg(peerIcon(p.device_kind), 26)}</div>
            <div class="device-info">
              <div class="device-name">${esc(p.name)}</div>
              <div class="device-id-mono">${esc(p.ip)}:${p.port}</div>
            </div>
            <span class="chip ${p.connected ? "online" : "warn"}">${p.connected ? "На связи" : "Рядом"}</span>
          </div>
        </div>
        ${
          !p.connected
            ? `<button class="primary-btn" id="btn-connect-peer">Подключиться</button>`
            : `<button class="primary-btn" id="btn-send-file-peer">${svg("upload", 18)}Отправить файл</button>
               <button class="secondary-btn" id="btn-open-clip-peer">${svg("clipboard", 18)}Отправить текст из буфера</button>`
        }
        <div class="group-title">О устройстве</div>
        <div class="card tight">
          <div class="row static"><div class="row-body"><div class="row-title">Идентификатор</div></div><div class="row-val wrap selectable">${esc(p.id)}</div></div>
          <div class="row-divider full"></div>
          <div class="row static"><div class="row-body"><div class="row-title">Адрес</div></div><div class="row-val selectable">${esc(p.ip)}:${p.port}</div></div>
          <div class="row-divider full"></div>
          <div class="row static"><div class="row-body"><div class="row-title">Платформа</div></div><div class="row-val">${esc(p.platform || "—")}</div></div>
          <div class="row-divider full"></div>
          <div class="row static"><div class="row-body"><div class="row-title">Тип устройства</div></div><div class="row-val">${peerKindLabel(p.device_kind)}</div></div>
        </div>
      `;
    }

    if (state.sub === "clipboard") {
      const items = s.clipboard_history
        .map(
          (c, i) => `${i > 0 ? '<div class="row-divider full"></div>' : ""}
            <div class="row static">
              <div class="row-body">
                <div class="row-title selectable" style="white-space:pre-wrap;word-break:break-word">${esc(c.text)}</div>
                <div class="row-sub">${c.outgoing ? "Отправлено" : "От " + esc(c.from)} · ${esc(c.time)}</div>
              </div>
            </div>`
        )
        .join("");
      return `
        ${subHeader("Буфер обмена", "Синхронизация ПК ↔ телефон")}
        <div class="card tight">
          <div class="row static">
            <div class="row-body">
              <div class="row-title">Автосинхронизация</div>
              <div class="row-sub">Копируете на ПК — сразу уходит на телефон</div>
            </div>
            <button class="switch ${s.clipboard_sync ? "on" : ""}" id="sw-clip"></button>
          </div>
        </div>
        <div class="card">
          <textarea id="clip-input" class="input-box" rows="3" placeholder="Введите текст для отправки на подключённые устройства..."></textarea>
          <button class="primary-btn" style="width:100%;margin:12px 0 0" id="btn-send-clip">Отправить</button>
        </div>
        <div class="group-title">История</div>
        <div class="card tight">${items || '<div class="empty"><div class="empty-sub">Пока пусто</div></div>'}</div>
      `;
    }

    if (state.sub === "files") {
      const list = s.transfers
        .map(
          (t, i) => `${i > 0 ? '<div class="row-divider full"></div>' : ""}
            <div class="row static">
              <div class="tile sm ${t.status === "done" ? "tone-green" : t.status === "error" ? "tone-orange" : "tone-blue"}">${svg("folder", 18)}</div>
              <div class="row-body">
                <div class="row-title">${esc(t.file_name)}</div>
                <div class="row-sub">${t.direction === "out" ? "→" : "←"} ${esc(t.peer_name)} · ${formatBytes(t.total_bytes)} · ${t.status === "done" ? "Готово" : t.status === "error" ? "Ошибка" : Math.round(t.progress * 100) + "%"}</div>
                ${t.status === "active" || t.status === "verifying" ? `<div class="progress-track"><div class="progress-fill" style="width:${Math.round(t.progress * 100)}%"></div></div>` : ""}
              </div>
            </div>`
        )
        .join("");
      return `
        ${subHeader("Файлы", "Прямая передача с BLAKE3 и докачкой")}
        <button class="primary-btn" id="btn-pick-file">${svg("upload", 18)}Выбрать и отправить файл</button>
        <button class="secondary-btn" id="btn-open-dl">${svg("folder", 18)}Открыть папку загрузок</button>
        <div class="group-title">Передачи</div>
        <div class="card tight">${list || '<div class="empty"><div class="empty-sub">Передач пока не было</div></div>'}</div>
      `;
    }

    if (state.sub === "notifs") {
      const list = s.notifications
        .map(
          (n, i) => `${i > 0 ? '<div class="row-divider full"></div>' : ""}
            <div class="row static">
              <div class="tile sm tone-purple">${svg("bell", 18)}</div>
              <div class="row-body">
                <div class="row-title">${esc(n.title)}</div>
                <div class="row-sub" style="white-space:normal">${esc(n.body)}</div>
                <div class="row-sub">${esc(n.from)} · ${esc(n.app)} · ${esc(n.time)}</div>
              </div>
            </div>`
        )
        .join("");
      return `
        ${subHeader("Уведомления", "Системные оповещения с телефона")}
        <div class="card tight">
          <div class="row static">
            <div class="row-body">
              <div class="row-title">Показывать системные уведомления</div>
              <div class="row-sub">Windows Toast / Linux D-Bus</div>
            </div>
            <button class="switch ${s.desktop_notifications ? "on" : ""}" id="sw-notif"></button>
          </div>
        </div>
        <div class="group-title">Полученные</div>
        <div class="card tight">${list || '<div class="empty"><div class="empty-sub">Уведомлений пока нет</div></div>'}</div>
      `;
    }

    if (state.sub === "mirror") {
      return `
        ${subHeader("Зеркало экрана", "Скоро")}
        <div class="card"><div class="empty">
          <div class="empty-title">Трансляция экрана в разработке</div>
          <div class="empty-sub">Когда будет готов видеоканал, здесь можно будет открыть экран смартфона прямо в окне ПК.</div>
        </div></div>
      `;
    }

    if (state.sub === "pair") {
      return `
        ${subHeader("Подключение", "Прямой вход по IP-адресу")}
        <div class="card">
          <div class="row-title" style="margin-bottom:8px">Адрес устройства в локальной сети</div>
          <input id="pair-ip" class="input-box" placeholder="192.168.1.42" />
          <div style="height:10px"></div>
          <input id="pair-port" class="input-box" value="42424" placeholder="Порт" />
          <button class="primary-btn" style="width:100%;margin:14px 0 0" id="btn-pair-connect">Подключиться</button>
        </div>
      `;
    }

    if (state.sub === "network") {
      return `
        ${subHeader("Сеть и соединение", "Локальный транспорт")}
        <div class="card tight">
          <div class="row static"><div class="row-body"><div class="row-title">Порт LAN</div></div><div class="row-val">${s.lan_port || "—"}</div></div>
          <div class="row-divider full"></div>
          <div class="row static"><div class="row-body"><div class="row-title">Найдено устройств</div></div><div class="row-val">${s.peers.length}</div></div>
          <div class="row-divider full"></div>
          <div class="row static"><div class="row-body"><div class="row-title">Протокол</div></div><div class="row-val">UDP + TCP + Noise XX</div></div>
        </div>
      `;
    }

    if (state.sub === "security") {
      return `
        ${subHeader("Безопасность и ключи", "Локальная криптография")}
        <div class="card tight">
          <div class="row static"><div class="row-body"><div class="row-title">Идентификатор устройства</div></div><div class="row-val wrap selectable">${esc(s.device_id)}</div></div>
          <div class="row-divider full"></div>
          <div class="row static"><div class="row-body"><div class="row-title">Отпечаток ключа</div></div><div class="row-val wrap selectable">${esc(s.fingerprint || "—")}</div></div>
          <div class="row-divider full"></div>
          <div class="row static"><div class="row-body"><div class="row-title">Шифрование</div></div><div class="row-val">Noise XX (X25519)</div></div>
        </div>
      `;
    }

    if (state.sub === "appearance") {
      return `
        ${subHeader("Внешний вид", "Единая тема со смартфоном")}
        <div class="card tight">
          ${[
            ["system", "Системная", "Подстраивается под ОС"],
            ["light", "Светлая", "Фирменный светло-голубой градиент"],
            ["dark", "Тёмная", "Графитовый фон"],
          ]
            .map(
              ([id, t, sub], i) => `${i > 0 ? '<div class="row-divider full"></div>' : ""}
              <button class="row" data-theme-pick="${id}">
                <div class="row-body"><div class="row-title">${t}</div><div class="row-sub">${sub}</div></div>
                <div class="row-val">${state.theme === id ? "✓" : ""}</div>
              </button>`
            )
            .join("")}
        </div>
      `;
    }

    if (state.sub === "core") {
      return `
        ${subHeader("Ядро и диагностика", "Rust-ядро braidwork-core")}
        <div class="card tight">
          <div class="row static"><div class="row-body"><div class="row-title">Версия</div></div><div class="row-val">${esc(s.core_version)}</div></div>
          <div class="row-divider full"></div>
          <div class="row static"><div class="row-body"><div class="row-title">Платформа</div></div><div class="row-val">${esc(s.platform)}</div></div>
          <div class="row-divider full"></div>
          <div class="row static"><div class="row-body"><div class="row-title">Протокол</div></div><div class="row-val">v1 (Protobuf)</div></div>
          <div class="row-divider full"></div>
          <div class="row static"><div class="row-body"><div class="row-title">Папка загрузок</div></div><div class="row-val wrap selectable">${esc(s.downloads_dir)}</div></div>
        </div>
      `;
    }

    return `
      ${subHeader("О приложении")}
      <div class="card" style="text-align:center;padding:28px 20px">
        <div class="tile lg" style="background:#2B8CF5;color:#fff;width:72px;height:72px;border-radius:22px;margin:0 auto">${svg("share", 38)}</div>
        <div style="font-size:24px;font-weight:700;margin-top:14px">Braidwork</div>
        <div class="screen-sub">Версия ${esc(s.core_version)} · ${esc(s.platform)}</div>
        <div class="empty-sub" style="margin-top:10px">Связь между устройствами без сервера и без аккаунта.</div>
      </div>
    `;
  }

  function bindEvents() {
    const q = (id) => document.getElementById(id);
    if (q("btn-back")) {
      q("btn-back").onclick = () => {
        state.sub = null;
        render();
      };
    }
    if (q("hdr-pair")) q("hdr-pair").onclick = () => { state.sub = "pair"; render(); };
    if (q("btn-open-pair")) q("btn-open-pair").onclick = () => { state.sub = "pair"; render(); };
    if (q("hdr-notifs")) q("hdr-notifs").onclick = () => { state.sub = "notifs"; render(); };
    if (q("btn-ble")) q("btn-ble").onclick = () => { state.bleOn = !state.bleOn; render(); };
    if (q("btn-softap")) q("btn-softap").onclick = () => { state.softApOn = !state.softApOn; render(); };

    document.querySelectorAll("[data-mode]").forEach((b) => {
      b.onclick = () => { state.mode = b.dataset.mode; render(); };
    });
    document.querySelectorAll("[data-filter]").forEach((b) => {
      b.onclick = () => { state.filter = b.dataset.filter; render(); };
    });
    document.querySelectorAll("[data-sub]").forEach((b) => {
      b.onclick = () => { state.sub = b.dataset.sub; render(); };
    });
    document.querySelectorAll("[data-peer]").forEach((b) => {
      b.onclick = () => {
        state.selectedPeerId = b.dataset.peer;
        state.sub = "device";
        render();
      };
    });
    document.querySelectorAll("[data-theme-pick]").forEach((b) => {
      b.onclick = () => {
        state.theme = b.dataset.themePick;
        localStorage.setItem("bw_theme", state.theme);
        applyTheme();
        render();
      };
    });

    if (q("btn-connect-peer")) {
      q("btn-connect-peer").onclick = async () => {
        const p = state.snap.peers.find((x) => x.id === state.selectedPeerId);
        if (!p) return;
        await invoke("connect_peer", { ip: p.ip, port: p.port });
        showToast("Подключение...");
      };
    }
    if (q("btn-send-file-peer")) {
      q("btn-send-file-peer").onclick = async () => {
        const sent = await invoke("pick_and_send_file", { target: state.selectedPeerId });
        if (sent) showToast("Файл добавлен в отправку");
      };
    }
    if (q("btn-open-clip-peer")) {
      q("btn-open-clip-peer").onclick = () => { state.sub = "clipboard"; render(); };
    }
    if (q("sw-clip")) {
      q("sw-clip").onclick = async () => {
        const next = !state.snap.clipboard_sync;
        state.snap.clipboard_sync = next;
        await invoke("set_settings", {
          clipboardSync: next,
          desktopNotifications: state.snap.desktop_notifications,
        });
        render();
      };
    }
    if (q("sw-notif")) {
      q("sw-notif").onclick = async () => {
        const next = !state.snap.desktop_notifications;
        state.snap.desktop_notifications = next;
        await invoke("set_settings", {
          clipboardSync: state.snap.clipboard_sync,
          desktopNotifications: next,
        });
        render();
      };
    }
    if (q("btn-send-clip")) {
      q("btn-send-clip").onclick = async () => {
        const text = (q("clip-input").value || "").trim();
        if (!text) return;
        await invoke("send_clipboard", { target: "all", text });
        q("clip-input").value = "";
        showToast("Отправлено в буфер");
      };
    }
    if (q("btn-pick-file")) {
      q("btn-pick-file").onclick = async () => {
        const sent = await invoke("pick_and_send_file", { target: "all" });
        if (sent) showToast("Отправка файла начата");
      };
    }
    if (q("btn-open-dl")) {
      q("btn-open-dl").onclick = () => invoke("open_downloads_folder");
    }
    if (q("btn-pair-connect")) {
      q("btn-pair-connect").onclick = async () => {
        const ip = (q("pair-ip").value || "").trim();
        const port = parseInt(q("pair-port").value, 10) || 42424;
        if (!ip) return;
        await invoke("connect_peer", { ip, port });
        showToast(`Подключение к ${ip}:${port}...`);
        state.sub = null;
        state.tab = "devices";
        render();
      };
    }
  }

  function render() {
    const app = document.getElementById("app");
    const screen = document.getElementById("screen");
    app.classList.toggle("view-devices", !state.sub && state.tab === "devices");
    app.classList.toggle("view-share", !state.sub && state.tab === "share");

    const html = state.sub
      ? renderSub()
      : state.tab === "home"
      ? renderHome()
      : state.tab === "devices"
      ? renderDevices()
      : state.tab === "share"
      ? renderShare()
      : state.tab === "family"
      ? renderFamily()
      : renderSettings();

    screen.innerHTML = html;
    renderNav();
    bindEvents();
  }

  let lastSnapJson = "";
  async function poll() {
    // Skip DOM rebuild when nothing changed or while user is typing.
    const active = document.activeElement;
    const typing = active && (active.tagName === "INPUT" || active.tagName === "TEXTAREA");
    const next = await invoke("get_snapshot");
    if (next) {
      const json = JSON.stringify(next);
      state.snap = next;
      if (json !== lastSnapJson && !typing) {
        lastSnapJson = json;
        const scrollTop = document.getElementById("screen").scrollTop;
        render();
        document.getElementById("screen").scrollTop = scrollTop;
      }
    }
  }

  render();
  poll();
  setInterval(poll, 1000);
})();
