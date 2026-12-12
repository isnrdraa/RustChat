pub const TOPBAR_LOGICAL_HEIGHT: f64 = 44.0;

/// Returns the self-contained HTML/CSS/JS shell for the 44px desktop (Windows/macOS) topbar and modal overlays.
pub fn topbar_html() -> &'static str {
    r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<style>
  :root {
    --bar-bg: #f0f2f5;
    --bar-border: #d1d7db;
    --text: #111b21;
    --btn-hover: #e2e7eb;
    --tab-active-bg: #d9fdd3;
    --tab-active-border: #00a884;
    --backdrop-bg: #e9edef;
    --modal-bg: #ffffff;
    --input-bg: #ffffff;
    --input-border: #d1d7db;
    --muted: #54656f;
    --danger: #d92d20;
    --banner-bg: #e2e7eb;
  }
  html[data-theme="dark"] {
    --bar-bg: #202c33;
    --bar-border: #2a3942;
    --text: #e9edef;
    --btn-hover: #2a3942;
    --tab-active-bg: #2a3942;
    --tab-active-border: #00a884;
    --backdrop-bg: #0b141a;
    --modal-bg: #202c33;
    --input-bg: #111b21;
    --input-border: #374751;
    --muted: #8696a0;
    --danger: #ef4444;
    --banner-bg: #2a3942;
  }
  * { box-sizing: border-box; user-select: none; }
  html, body {
    margin: 0;
    padding: 0;
    width: 100%;
    height: 100%;
    overflow: hidden;
    background: transparent;
    color: var(--text);
    font-family: "Segoe UI", system-ui, sans-serif;
    font-size: 13px;
  }
  #bar {
    height: 44px;
    width: 100%;
    padding: 0 8px;
    background: var(--bar-bg);
    border-bottom: 1px solid var(--bar-border);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  #left {
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
    overflow-x: auto;
  }
  #profiles {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  #right {
    display: flex;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;
  }
  button {
    border: 1px solid transparent;
    background: transparent;
    color: var(--text);
    border-radius: 6px;
    height: 30px;
    padding: 0 10px;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-family: inherit;
    font-size: 13px;
    white-space: nowrap;
  }
  button:hover {
    background: var(--btn-hover);
    border-color: var(--bar-border);
  }
  button.icon-btn {
    width: 30px;
    padding: 0;
  }
  button.tab-btn.active {
    background: var(--tab-active-bg);
    border-color: var(--tab-active-border);
    font-weight: 600;
  }
  button.icon-btn.active {
    background: var(--tab-active-bg);
    border-color: var(--tab-active-border);
  }
  svg {
    width: 16px;
    height: 16px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  #status-pill {
    display: none;
    align-items: center;
    gap: 6px;
    max-width: 260px;
    padding: 0 8px;
    height: 26px;
    border-radius: 6px;
    background: var(--banner-bg);
    font-size: 12px;
  }
  #status-pill.visible {
    display: inline-flex;
  }
  #status-text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  #status-open {
    height: 20px;
    padding: 0 6px;
    font-size: 11px;
    border-color: var(--bar-border);
  }
  #status-close {
    height: 20px;
    width: 20px;
    padding: 0;
    font-size: 13px;
    line-height: 1;
    border-color: transparent;
  }
  #modal-backdrop {
    display: none;
    position: fixed;
    top: 44px;
    left: 0;
    right: 0;
    bottom: 0;
    background: var(--backdrop-bg);
    align-items: center;
    justify-content: center;
    padding: 16px;
  }
  #modal-backdrop.open {
    display: flex;
  }
  #modal-card {
    width: 100%;
    max-width: 400px;
    background: var(--modal-bg);
    color: var(--text);
    border: 1px solid var(--bar-border);
    border-radius: 10px;
    padding: 18px;
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.28);
  }
  #modal-title {
    margin: 0 0 8px 0;
    font-size: 15px;
    font-weight: 600;
  }
  #modal-body {
    margin: 0 0 12px 0;
    font-size: 13px;
    line-height: 1.45;
    white-space: pre-line;
  }
  #modal-input {
    display: none;
    width: 100%;
    height: 34px;
    padding: 0 10px;
    margin-bottom: 14px;
    border-radius: 6px;
    border: 1px solid var(--input-border);
    background: var(--input-bg);
    color: var(--text);
    font-family: inherit;
    font-size: 13px;
    outline: none;
  }
  #modal-input:focus {
    border-color: var(--tab-active-border);
  }
  #modal-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  #modal-cancel {
    border-color: var(--bar-border);
  }
  #modal-confirm {
    background: #00a884;
    border-color: #00a884;
    color: #ffffff;
    font-weight: 600;
  }
  #modal-confirm.danger {
    background: var(--danger);
    border-color: var(--danger);
  }
  #settings-backdrop {
    display: none;
    position: fixed;
    top: 44px;
    left: 0;
    right: 0;
    bottom: 0;
    background: var(--backdrop-bg);
    align-items: center;
    justify-content: center;
    padding: 16px;
  }
  #settings-backdrop.open {
    display: flex;
  }
  #settings-card {
    width: 100%;
    max-width: 520px;
    max-height: calc(100vh - 76px);
    background: var(--modal-bg);
    color: var(--text);
    border: 1px solid var(--bar-border);
    border-radius: 10px;
    padding: 16px 18px;
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.28);
    display: flex;
    flex-direction: column;
    gap: 12px;
    overflow: hidden;
  }
  #settings-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  #settings-title {
    margin: 0;
    font-size: 16px;
    font-weight: 600;
  }
  #settings-tabs {
    display: flex;
    gap: 4px;
    border-bottom: 1px solid var(--bar-border);
    padding-bottom: 8px;
  }
  .stab-btn {
    border-color: transparent;
    color: var(--muted);
    font-weight: 500;
  }
  .stab-btn.active {
    background: var(--tab-active-bg);
    border-color: var(--tab-active-border);
    color: var(--text);
    font-weight: 600;
  }
  #settings-body {
    overflow-y: auto;
    padding-right: 2px;
  }
  .settings-pane {
    display: none;
    flex-direction: column;
    gap: 12px;
  }
  .settings-pane.active {
    display: flex;
  }
  .srow {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .scol {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .sbtn-row {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .sbtn-outline {
    border-color: var(--bar-border);
  }
  .sbtn-primary {
    background: #00a884;
    border-color: #00a884;
    color: #ffffff;
    font-weight: 600;
  }
  .sbtn-primary:hover {
    background: #008f6f;
    border-color: #008f6f;
  }
  .sbtn-danger {
    background: var(--danger);
    border-color: var(--danger);
    color: #ffffff;
    font-weight: 600;
  }
  .sbtn-danger:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .sinput {
    flex: 1;
    min-width: 0;
    height: 30px;
    padding: 0 8px;
    border-radius: 6px;
    border: 1px solid var(--input-border);
    background: var(--input-bg);
    color: var(--text);
    font-family: inherit;
    font-size: 12px;
  }
  .switch-btn {
    width: 42px;
    height: 24px;
    padding: 2px;
    border-radius: 999px;
    border: 1px solid var(--input-border);
    background: var(--btn-hover);
    justify-content: flex-start;
    transition: background 120ms ease;
  }
  .switch-btn.on {
    background: #00a884;
    border-color: #00a884;
    justify-content: flex-end;
  }
  .switch-knob {
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: #ffffff;
  }
  .zoom-val {
    min-width: 44px;
    text-align: center;
    font-weight: 600;
  }
  .about-wrap {
    align-items: center;
    text-align: center;
    padding: 8px 4px;
  }
  .about-logo {
    width: 52px;
    height: 52px;
  }
  .about-name {
    font-size: 16px;
    font-weight: 700;
    margin: 2px 0 0 0;
  }
  .about-sub {
    margin: 0;
    line-height: 1.4;
  }
  .about-meta {
    margin: 0;
    font-size: 12px;
    color: var(--muted);
  }
  .link-btn {
    border: 0;
    padding: 0 4px;
    height: auto;
    color: #00a884;
    font-weight: 600;
  }
  .link-btn:hover {
    background: transparent;
    border-color: transparent;
    text-decoration: underline;
  }
  #settings-footer {
    display: flex;
    justify-content: flex-end;
    border-top: 1px solid var(--bar-border);
    padding-top: 10px;
  }
</style>
</head>
<body>
  <div id="bar">
    <div id="left">
      <div id="profiles"></div>
      <button id="btn-add" class="icon-btn" type="button">
        <svg viewBox="0 0 24 24"><path d="M12 5v14M5 12h14"/></svg>
      </button>
    </div>
    <div id="right">
      <div id="status-pill">
        <span id="status-text"></span>
        <button id="status-open" type="button"></button>
        <button id="status-close" type="button">&times;</button>
      </div>
      <button id="btn-reload" class="icon-btn" type="button">
        <svg viewBox="0 0 24 24"><path d="M21 12a9 9 0 1 1-2.64-6.36"/><path d="M21 3v6h-6"/></svg>
      </button>
      <button id="btn-blur" class="icon-btn" type="button"></button>
      <button id="btn-theme" class="icon-btn" type="button"></button>
      <button id="btn-downloads" class="icon-btn" type="button">
        <svg viewBox="0 0 24 24"><path d="M12 3v12"/><path d="m7 10 5 5 5-5"/><path d="M5 20h14"/></svg>
      </button>
      <button id="btn-settings" class="icon-btn" type="button">
        <svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg>
      </button>
    </div>
  </div>

  <div id="settings-backdrop">
    <div id="settings-card">
      <div id="settings-header">
        <h3 id="settings-title"></h3>
      </div>
      <div id="settings-tabs">
        <button id="stab-general" class="stab-btn active" type="button"></button>
        <button id="stab-profile" class="stab-btn" type="button"></button>
        <button id="stab-updates" class="stab-btn" type="button"></button>
        <button id="stab-about" class="stab-btn" type="button"></button>
      </div>
      <div id="settings-body">
        <div id="spane-general" class="settings-pane active">
          <div class="srow">
            <span id="lbl-lang"></span>
            <div class="sbtn-row">
              <button id="btn-lang-en" class="sbtn-outline" type="button">English</button>
              <button id="btn-lang-id" class="sbtn-outline" type="button">Bahasa Indonesia</button>
            </div>
          </div>
          <div class="scol">
            <span id="lbl-downloads"></span>
            <div class="sbtn-row">
              <input id="inp-downloads" class="sinput" type="text" readonly />
              <button id="btn-dl-change" class="sbtn-outline" type="button"></button>
              <button id="btn-dl-reset" class="sbtn-outline" type="button"></button>
            </div>
          </div>
          <div class="srow">
            <span id="lbl-autostart"></span>
            <button id="sw-autostart" class="switch-btn" type="button"><span class="switch-knob"></span></button>
          </div>
          <div class="srow">
            <span id="lbl-zoom"></span>
            <div class="sbtn-row">
              <button id="btn-zoom-out" class="sbtn-outline" type="button">-</button>
              <span id="lbl-zoom-val" class="zoom-val">100%</span>
              <button id="btn-zoom-in" class="sbtn-outline" type="button">+</button>
              <button id="btn-zoom-reset" class="sbtn-outline" type="button"></button>
            </div>
          </div>
        </div>

        <div id="spane-profile" class="settings-pane">
          <strong id="lbl-active-profile"></strong>
          <button id="btn-prof-rename" class="sbtn-outline" type="button"></button>
          <div class="sbtn-row">
            <button id="btn-prof-left" class="sbtn-outline" style="flex:1" type="button"></button>
            <button id="btn-prof-right" class="sbtn-outline" style="flex:1" type="button"></button>
          </div>
          <button id="btn-prof-cache" class="sbtn-outline" type="button"></button>
          <button id="btn-prof-unload" class="sbtn-outline" type="button"></button>
          <button id="btn-prof-remove" class="sbtn-danger" type="button"></button>
        </div>

        <div id="spane-updates" class="settings-pane">
          <strong id="lbl-upd-version"></strong>
          <div class="srow">
            <span id="lbl-auto-updates"></span>
            <button id="sw-auto-updates" class="switch-btn" type="button"><span class="switch-knob"></span></button>
          </div>
          <div>
            <button id="btn-upd-check" class="sbtn-primary" type="button"></button>
          </div>
        </div>

        <div id="spane-about" class="settings-pane about-wrap">
          <svg class="about-logo" viewBox="0 0 32 32" style="width:52px;height:52px;fill:none;stroke:none;">
            <rect x="2" y="2" width="28" height="28" rx="7" fill="#00a884"/>
            <path d="M8.5 11.5C8.5 10.12 9.62 9 11 9h10c1.38 0 2.5 1.12 2.5 2.5v7.5c0 1.38-1.12 2.5-2.5 2.5H14l-4.5 3v-3C8.94 21.3 8.5 20.5 8.5 19v-7.5z" fill="#ffffff"/>
            <rect x="11.5" y="12.5" width="9" height="1.8" rx="0.9" fill="#00a884"/>
            <rect x="11.5" y="16" width="6" height="1.8" rx="0.9" fill="#00a884"/>
          </svg>
          <p id="lbl-about-name" class="about-name"></p>
          <p id="lbl-about-tagline" class="about-sub"></p>
          <div class="sbtn-row" style="justify-content:center;">
            <span id="lbl-about-created"></span>
            <button id="btn-about-author" class="link-btn" type="button">@isnrdraa</button>
          </div>
          <p id="lbl-about-meta" class="about-meta"></p>
          <div class="sbtn-row" style="justify-content:center; margin-top:4px;">
            <button id="btn-about-repo" class="sbtn-outline" type="button"></button>
            <button id="btn-about-issues" class="sbtn-outline" type="button"></button>
          </div>
        </div>
      </div>
      <div id="settings-footer">
        <button id="btn-settings-close" class="sbtn-outline" type="button"></button>
      </div>
    </div>
  </div>

  <div id="modal-backdrop">
    <div id="modal-card">
      <h3 id="modal-title"></h3>
      <p id="modal-body"></p>
      <input id="modal-input" type="text" />
      <div id="modal-actions">
        <button id="modal-cancel" type="button"></button>
        <button id="modal-confirm" type="button"></button>
      </div>
    </div>
  </div>

<script>
(function() {
  var SUN_SVG = '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41"/></svg>';
  var MOON_SVG = '<svg viewBox="0 0 24 24"><path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z"/></svg>';
  var EYE_OFF_SVG = '<svg viewBox="0 0 24 24"><path d="M17.94 17.94A10.94 10.94 0 0 1 12 20c-7 0-11-8-11-8a21.77 21.77 0 0 1 5.06-6.94"/><path d="M1 1l22 22"/><path d="M9.9 4.24A9.12 9.12 0 0 1 12 4c7 0 11 8 11 8a21.8 21.8 0 0 1-3.17 4.49"/></svg>';
  var EYE_ON_SVG = '<svg viewBox="0 0 24 24"><path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z"/><circle cx="12" cy="12" r="3"/></svg>';

  var currentModal = null;
  var settingsOpen = false;
  var statusTimer = null;
  var currentStatusAction = null;

  function post(payload) {
    window.ipc.postMessage(JSON.stringify(payload));
  }

  document.getElementById('btn-add').onclick = function() { post({ type: 'open_add_modal' }); };
  document.getElementById('btn-reload').onclick = function() { post({ type: 'reload' }); };
  document.getElementById('btn-blur').onclick = function() { post({ type: 'toggle_blur' }); };
  document.getElementById('btn-theme').onclick = function() { post({ type: 'toggle_theme' }); };
  document.getElementById('btn-downloads').onclick = function() { post({ type: 'open_downloads' }); };
  document.getElementById('btn-settings').onclick = function() { post({ type: 'open_settings' }); };
  document.getElementById('status-open').onclick = function() {
    if (currentStatusAction === 'install_update') {
      post({ type: 'install_update' });
    } else {
      post({ type: 'open_last_download' });
      document.getElementById('status-pill').classList.remove('visible');
    }
  };
  document.getElementById('status-close').onclick = function() {
    document.getElementById('status-pill').classList.remove('visible');
    if (statusTimer) clearTimeout(statusTimer);
  };

  function closeModal() {
    currentModal = null;
    document.getElementById('modal-backdrop').classList.remove('open');
    post({ type: 'modal_expand', open: false });
  }

  function submitModal() {
    if (!currentModal) return;
    var kind = currentModal.kind;
    var val = document.getElementById('modal-input').value;
    closeModal();
    if (kind === 'add') {
      post({ type: 'add_profile', name: val });
    } else if (kind === 'rename') {
      post({ type: 'rename_profile', name: val });
    } else if (kind === 'remove') {
      post({ type: 'remove_profile' });
    }
  }

  document.getElementById('modal-cancel').onclick = closeModal;
  document.getElementById('modal-confirm').onclick = submitModal;
  document.getElementById('modal-backdrop').onclick = function(e) {
    if (e.target === this && currentModal && currentModal.showCancel) {
      closeModal();
    }
  };
  document.getElementById('modal-input').onkeydown = function(e) {
    if (e.key === 'Enter') { e.preventDefault(); submitModal(); }
    if (e.key === 'Escape') { e.preventDefault(); closeModal(); }
  };

  function closeSettings() {
    settingsOpen = false;
    document.getElementById('settings-backdrop').classList.remove('open');
    post({ type: 'modal_expand', open: false });
  }

  function switchSettingsTab(tab) {
    ['general', 'profile', 'updates', 'about'].forEach(function(name) {
      document.getElementById('stab-' + name).classList.toggle('active', name === tab);
      document.getElementById('spane-' + name).classList.toggle('active', name === tab);
    });
  }

  document.getElementById('stab-general').onclick = function() { switchSettingsTab('general'); };
  document.getElementById('stab-profile').onclick = function() { switchSettingsTab('profile'); };
  document.getElementById('stab-updates').onclick = function() { switchSettingsTab('updates'); };
  document.getElementById('stab-about').onclick = function() { switchSettingsTab('about'); };
  document.getElementById('btn-settings-close').onclick = closeSettings;
  document.getElementById('settings-backdrop').onclick = function(e) {
    if (e.target === this) closeSettings();
  };

  document.getElementById('btn-lang-en').onclick = function() { post({ type: 'set_language', code: 'en' }); };
  document.getElementById('btn-lang-id').onclick = function() { post({ type: 'set_language', code: 'id' }); };
  document.getElementById('btn-dl-change').onclick = function() { post({ type: 'change_downloads' }); };
  document.getElementById('btn-dl-reset').onclick = function() { post({ type: 'reset_downloads' }); };
  document.getElementById('sw-autostart').onclick = function() { post({ type: 'toggle_autostart' }); };
  document.getElementById('btn-zoom-out').onclick = function() { post({ type: 'zoom_out' }); };
  document.getElementById('btn-zoom-in').onclick = function() { post({ type: 'zoom_in' }); };
  document.getElementById('btn-zoom-reset').onclick = function() { post({ type: 'zoom_reset' }); };
  document.getElementById('btn-prof-rename').onclick = function() { post({ type: 'open_rename_modal' }); };
  document.getElementById('btn-prof-left').onclick = function() { post({ type: 'move_profile', delta: -1 }); };
  document.getElementById('btn-prof-right').onclick = function() { post({ type: 'move_profile', delta: 1 }); };
  document.getElementById('btn-prof-cache').onclick = function() { post({ type: 'clear_cache' }); };
  document.getElementById('btn-prof-unload').onclick = function() { post({ type: 'unload_inactive' }); };
  document.getElementById('btn-prof-remove').onclick = function() { post({ type: 'open_remove_modal' }); };
  document.getElementById('sw-auto-updates').onclick = function() { post({ type: 'toggle_auto_updates' }); };
  document.getElementById('btn-upd-check').onclick = function() { post({ type: 'check_updates' }); };
  document.getElementById('btn-about-author').onclick = function() { post({ type: 'open_external_url', url: 'https://github.com/isnrdraa' }); };
  document.getElementById('btn-about-repo').onclick = function() { post({ type: 'open_external_url', url: 'https://github.com/isnrdraa/RustChat' }); };
  document.getElementById('btn-about-issues').onclick = function() { post({ type: 'open_external_url', url: 'https://github.com/isnrdraa/RustChat/issues' }); };

  window.addEventListener('keydown', function(e) {
    if (e.key === 'Escape' && currentModal) {
      e.preventDefault();
      closeModal();
      return;
    }
    if (e.key === 'Escape' && settingsOpen) {
      e.preventDefault();
      closeSettings();
      return;
    }
    if (e.key === 'F5') {
      e.preventDefault();
      post({ type: 'shortcut', action: 'reload' });
      return;
    }
    var isMac = /Mac|iPhone|iPad|iPod/i.test(navigator.platform || '');
    var modKey = isMac ? e.metaKey : e.ctrlKey;
    if (!modKey) return;
    if (e.shiftKey && (e.key === 'b' || e.key === 'B')) {
      e.preventDefault();
      post({ type: 'shortcut', action: 'toggle_blur' });
    } else if (e.key >= '1' && e.key <= '9') {
      e.preventDefault();
      post({ type: 'shortcut', action: 'profile_index', index: parseInt(e.key, 10) - 1 });
    } else if (e.key === 'r' || e.key === 'R') {
      e.preventDefault();
      post({ type: 'shortcut', action: 'reload' });
    } else if (e.key === '+' || e.key === '=') {
      e.preventDefault();
      post({ type: 'shortcut', action: 'zoom_in' });
    } else if (e.key === '-') {
      e.preventDefault();
      post({ type: 'shortcut', action: 'zoom_out' });
    } else if (e.key === '0') {
      e.preventDefault();
      post({ type: 'shortcut', action: 'zoom_reset' });
    } else if (e.key === 'q' || e.key === 'Q') {
      e.preventDefault();
      post({ type: 'shortcut', action: 'quit' });
    }
  });

  window.rustchatUpdate = function(state) {
    document.documentElement.setAttribute('data-theme', state.dark ? 'dark' : 'light');

    var container = document.getElementById('profiles');
    container.innerHTML = '';
    state.profiles.forEach(function(p) {
      var btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'tab-btn' + (p.id === state.activeId ? ' active' : '');
      btn.textContent = p.unread > 0 ? (p.name + ' (' + p.unread + ')') : p.name;
      btn.onclick = function() { post({ type: 'select_profile', id: p.id }); };
      container.appendChild(btn);
    });

    document.getElementById('btn-add').title = state.tooltips.add;
    document.getElementById('btn-reload').title = state.tooltips.reload;
    document.getElementById('btn-downloads').title = state.tooltips.downloads;
    document.getElementById('btn-settings').title = state.tooltips.settings;

    var blurBtn = document.getElementById('btn-blur');
    blurBtn.innerHTML = state.privacyBlur ? EYE_ON_SVG : EYE_OFF_SVG;
    blurBtn.title = state.tooltips.blur;
    blurBtn.className = 'icon-btn' + (state.privacyBlur ? ' active' : '');

    var themeBtn = document.getElementById('btn-theme');
    themeBtn.innerHTML = state.dark ? SUN_SVG : MOON_SVG;
    themeBtn.title = state.tooltips.theme;

    if (state.statusMessage) {
      var pill = document.getElementById('status-pill');
      document.getElementById('status-text').textContent = state.statusMessage;
      currentStatusAction = state.statusAction || (state.hasDownloadDir ? 'open_folder' : null);
      var openBtn = document.getElementById('status-open');
      openBtn.textContent = state.statusActionLabel || state.openFolderLabel;
      openBtn.style.display = currentStatusAction ? 'inline-flex' : 'none';
      document.getElementById('status-close').style.display = state.statusSticky ? 'inline-flex' : 'none';
      pill.classList.add('visible');
      if (statusTimer) clearTimeout(statusTimer);
      if (!state.statusSticky) {
        statusTimer = setTimeout(function() {
          pill.classList.remove('visible');
        }, 5000);
      }
    }
  };

  window.rustchatOpenModal = function(modal) {
    settingsOpen = false;
    document.getElementById('settings-backdrop').classList.remove('open');
    currentModal = modal;
    document.getElementById('modal-title').textContent = modal.title;
    document.getElementById('modal-body').textContent = modal.body;

    var input = document.getElementById('modal-input');
    if (modal.showInput) {
      input.style.display = 'block';
      input.value = modal.initialValue || '';
    } else {
      input.style.display = 'none';
      input.value = '';
    }

    var cancelBtn = document.getElementById('modal-cancel');
    if (modal.showCancel) {
      cancelBtn.style.display = 'inline-flex';
      cancelBtn.textContent = modal.cancelLabel;
    } else {
      cancelBtn.style.display = 'none';
    }

    var confirmBtn = document.getElementById('modal-confirm');
    confirmBtn.textContent = modal.confirmLabel;
    confirmBtn.className = modal.danger ? 'danger' : '';

    document.getElementById('modal-backdrop').classList.add('open');
    if (modal.showInput) {
      setTimeout(function() { input.focus(); input.select(); }, 30);
    }
  };

  window.rustchatRefreshSettings = function(s) {
    document.getElementById('settings-title').textContent = s.title;
    document.getElementById('stab-general').textContent = s.tabGeneral;
    document.getElementById('stab-profile').textContent = s.tabProfile;
    document.getElementById('stab-updates').textContent = s.tabUpdates;
    document.getElementById('stab-about').textContent = s.tabAbout;

    document.getElementById('lbl-lang').textContent = s.langLabel;
    document.getElementById('btn-lang-en').className = s.langCode === 'en' ? 'sbtn-primary' : 'sbtn-outline';
    document.getElementById('btn-lang-id').className = s.langCode === 'id' ? 'sbtn-primary' : 'sbtn-outline';

    document.getElementById('lbl-downloads').textContent = s.downloadsLabel;
    document.getElementById('inp-downloads').value = s.downloadsDir;
    document.getElementById('btn-dl-change').textContent = s.downloadsChange;
    document.getElementById('btn-dl-reset').textContent = s.downloadsReset;

    document.getElementById('lbl-autostart').textContent = s.autostartLabel;
    document.getElementById('sw-autostart').className = 'switch-btn' + (s.autostart ? ' on' : '');

    document.getElementById('lbl-zoom').textContent = s.zoomLabel;
    document.getElementById('lbl-zoom-val').textContent = s.zoomPercent + '%';
    document.getElementById('btn-zoom-reset').textContent = s.zoomReset;

    document.getElementById('lbl-active-profile').textContent = s.activeProfileLabel;
    document.getElementById('btn-prof-rename').textContent = s.renameLabel;
    document.getElementById('btn-prof-left').textContent = s.moveLeftLabel;
    document.getElementById('btn-prof-right').textContent = s.moveRightLabel;
    document.getElementById('btn-prof-cache').textContent = s.clearCacheLabel;
    document.getElementById('btn-prof-unload').textContent = s.unloadInactiveLabel;
    var rmBtn = document.getElementById('btn-prof-remove');
    rmBtn.textContent = s.removeLabel;
    rmBtn.disabled = !s.canRemoveProfile;

    document.getElementById('lbl-upd-version').textContent = s.versionLabel;
    document.getElementById('lbl-auto-updates').textContent = s.autoUpdatesLabel;
    document.getElementById('sw-auto-updates').className = 'switch-btn' + (s.autoCheckUpdates ? ' on' : '');
    document.getElementById('btn-upd-check').textContent = s.checkUpdatesLabel;

    document.getElementById('lbl-about-name').textContent = 'RustChat v' + s.version;
    document.getElementById('lbl-about-tagline').textContent = s.aboutTagline;
    document.getElementById('lbl-about-created').textContent = s.aboutCreatedBy;
    document.getElementById('lbl-about-meta').textContent = 'WebView2 (tao + wry)  |  ' + s.aboutLicense;
    document.getElementById('btn-about-repo').textContent = s.aboutRepoBtn;
    document.getElementById('btn-about-issues').textContent = s.aboutIssuesBtn;
    document.getElementById('btn-settings-close').textContent = s.closeLabel;
  };

  window.rustchatOpenSettings = function(s) {
    currentModal = null;
    document.getElementById('modal-backdrop').classList.remove('open');
    window.rustchatRefreshSettings(s);
    settingsOpen = true;
    document.getElementById('settings-backdrop').classList.add('open');
  };

  post({ type: 'topbar_ready' });
})();
</script>
</body>
</html>
"##
}
