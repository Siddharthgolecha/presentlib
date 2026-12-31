(() => {
  const platform = document.getElementById('platform');
  const arch = document.getElementById('arch');
  const status = document.getElementById('status');
  const instructions = document.getElementById('instructions');
  const cards = document.querySelectorAll('[data-os]');
  const primary = document.getElementById('primary');
  const action = document.getElementById('action');
  const install = document.getElementById('install');
  const verify = document.getElementById('verify');
  const releasePage = 'https://github.com/Siddharthgolecha/presentlib/releases/latest';
  const ua = navigator.userAgent;
  if (/Windows/i.test(ua)) platform.value = 'windows';
  else if (/Macintosh|Mac OS X/i.test(ua) && !/Mobile|iPhone|iPad/i.test(ua)) platform.value = 'mac';
  else if (/Linux/i.test(ua) && !/Android/i.test(ua)) platform.value = 'linux';
  // User-agent strings routinely mask architecture; only use explicit signals.
  if (/aarch64|arm64/i.test(ua)) arch.value = 'arm64';
  else if (/x86_64|x64|amd64|Win64|WOW64/i.test(ua) && platform.value !== 'mac') arch.value = 'x64';
  let release = null;
  let loading = true;
  function asset(name) {
    const item = release && release.assets.find(a => a.name === name);
    return item ? `https://github.com/Siddharthgolecha/presentlib/releases/download/${encodeURIComponent(release.tag_name)}/${encodeURIComponent(name)}` : '';
  }
  function link(name, label) {
    if (loading) return '';
    if (!release) return `<a href="${releasePage}">View latest release</a>`;
    const url = asset(name);
    return url ? `<a class="button" href="${url}">${label}</a>` : `<p>${label} is not available in this release. <a href="${releasePage}">See release downloads</a>.</p>`;
  }
  function render() {
    const os = platform.value, cpu = arch.value;
    let html = '';
    if (os === 'mac') {
      html = '<h2>Install with Homebrew</h2><p>In Terminal, run:</p><pre>brew install siddharthgolecha/presentlib/presentlib</pre><p>Or download the installer for your processor, open the package and follow the prompts.</p>';
      if (cpu) html += link(`presentlib-${cpu === 'arm64' ? 'aarch64' : 'x86_64'}-apple-darwin.pkg`, 'Download macOS installer');
      else html += '<p>Choose your processor to see the installer.</p>';
    } else if (os === 'windows') {
      html = '<h2>Install on Windows</h2>';
      if (cpu === 'arm64') html += '<p>Windows ARM is not currently supported. <a href="https://github.com/Siddharthgolecha/presentlib/blob/main/docs/api-reference.md#command-line">Build from source</a>.</p>';
      else if (cpu === 'x64') {
        if (asset('presentlib-x86_64-pc-windows-gnu-setup.exe')) html += link('presentlib-x86_64-pc-windows-gnu-setup.exe', 'Download Windows installer') + '<p>Open the downloaded installer and follow the prompts. Open a new PowerShell window and run <code>presentlib --version</code>.</p>';
        else {
          const zip = 'presentlib-x86_64-pc-windows-gnu.zip';
          html += link(zip, 'Download Windows ZIP');
          if (asset(zip)) html += '<p>Extract the ZIP, then run <code>.\\presentlib.exe --version</code> in PowerShell from the extracted folder.</p>';
        }
      }
      else html += '<p>Choose your processor to see the installer.</p>';
    } else if (os === 'linux') {
      html = '<h2>Install on Linux</h2><p>Packages require glibc 2.39 or newer.</p>';
      if (cpu) {
        const target = cpu === 'arm64' ? 'aarch64' : 'x86_64';
        for (const [format, distro, command] of [['deb', 'Debian or Ubuntu', 'apt'], ['rpm', 'Fedora', 'dnf']]) {
          const name = `presentlib-${target}-linux-gnu.${format}`;
          html += link(name, `Download .${format}`);
          if (asset(name)) html += `<p>On ${distro}, run this from the download folder</p><pre>sudo ${command} install ./${name}</pre>`;
        }
      } else html += '<p>Choose your processor to see packages and instructions.</p>';
    } else html = '<p>Choose your operating system to see installation instructions.</p>';
    instructions.innerHTML = html;
    for (const card of cards) {
      card.setAttribute('aria-pressed', String(card.dataset.os === os));
    }
    verify.hidden = !(os === 'mac' || (os === 'linux' && instructions.querySelector('.button')));
    const download = instructions.querySelector('.button');
    primary.href = os === 'windows' && download ? download.href : os ? '#install' : '#platforms';
    action.textContent = os === 'windows' && download ? download.textContent :
      ({mac: 'Install on macOS', linux: 'Install on Linux', windows: 'Install on Windows'})[os] || 'Choose your platform';
  }
  for (const card of cards) {
    card.addEventListener('click', () => {
      platform.value = card.dataset.os;
      render();
      install.focus({preventScroll: true});
      install.scrollIntoView({block: 'start'});
    });
  }
  platform.addEventListener('change', render); arch.addEventListener('change', render);
  render();
  fetch('https://api.github.com/repos/Siddharthgolecha/presentlib/releases/latest').then(r => { if (!r.ok) throw Error(); return r.json(); }).then(data => {
    if (!Array.isArray(data.assets) || typeof data.tag_name !== 'string') throw Error();
    release = data;
    status.textContent = `Latest stable release: ${data.tag_name}`;
  }).catch(() => {
    status.textContent = 'Could not load release downloads. Use the Releases link above.';
  }).finally(() => {
    loading = false;
    render();
  });
})();
