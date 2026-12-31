(() => {
  const root = document.documentElement;
  const key = 'presentlib-theme';
  const system = matchMedia('(prefers-color-scheme: dark)');
  const modes = ['system', 'light', 'dark'];
  let preference = 'system';
  try {
    const stored = localStorage.getItem(key);
    if (modes.includes(stored)) preference = stored;
  } catch {}

  function apply() {
    root.dataset.themePref = preference;
    root.dataset.theme = preference === 'system' ? (system.matches ? 'dark' : 'light') : preference;
    const button = document.getElementById('theme');
    if (button) {
      const name = preference[0].toUpperCase() + preference.slice(1);
      button.setAttribute('aria-label', 'Colour theme: ' + name + '. Change theme');
    }
  }

  // Apply the saved palette before first paint, then bind the header control.
  apply();
  document.addEventListener('DOMContentLoaded', () => {
    apply();
    document.getElementById('theme').addEventListener('click', () => {
      preference = modes[(modes.indexOf(preference) + 1) % modes.length];
      try { localStorage.setItem(key, preference); } catch {}
      apply();
    });
    system.addEventListener('change', () => {
      if (preference === 'system') apply();
    });
  });
})();
