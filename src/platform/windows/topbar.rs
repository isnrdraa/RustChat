pub const TOPBAR_LOGICAL_HEIGHT: f64 = 44.0;

/// Returns the self-contained HTML/CSS/JS shell for the 44px Windows topbar and modal overlays.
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
      <button id="btn-menu" class="icon-btn" type="button">
        <svg viewBox="0 0 24 24"><path d="M4 6h16M4 12h16M4 18h16"/></svg>
      </button>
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
  document.getElementById('btn-menu').onclick = function() { post({ type: 'open_menu' }); };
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

  window.addEventListener('keydown', function(e) {
    if (e.key === 'Escape' && currentModal) {
      e.preventDefault();
      closeModal();
      return;
    }
    if (e.key === 'F5') {
      e.preventDefault();
      post({ type: 'shortcut', action: 'reload' });
      return;
    }
    if (!e.ctrlKey) return;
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
    document.getElementById('btn-menu').title = state.tooltips.menu;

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

  post({ type: 'topbar_ready' });
})();
</script>
</body>
</html>
"##
}
