// bun examples/try-popup.mjs — a hands-on demo with the real core and simulated AirPods.
import { Session } from '../lib/session.mjs';

async function setup() {
  const qt = await window.qtReady;
  const airpods = qt.bt.devices[0];
  document.title = 'QuickTooth · Popup preview';
  document.body.classList.remove('qt-no-panel');
  document.querySelector('#screen').style.cursor = 'default';
  const controls = document.querySelector('#panel');
  controls.innerHTML = `
    <style>
      #panel { position: absolute; left: 24px; top: 24px; width: 290px; height: auto; padding: 20px;
               border: 1px solid #ffffff24; border-radius: 12px; font-size: 13px; }
      #panel h1 { font-size: 18px; }
      #panel p { color: var(--panel-muted); line-height: 1.45; margin: 6px 0 16px; }
      #panel button { cursor: pointer; padding: 6px 10px; }
      #panel .row { margin-top: 8px; }
      #panel footer { margin-top: 18px; display: flex; justify-content: space-between; }
    </style>
    <h1>QuickTooth</h1>
    <p>Try the menu or right-click the tray icon. Bluetooth and Windows settings are simulated.</p>
    <h2>AirPods</h2>
    <div class="row" id="places">
      <button value="out">Both out</button><button value="left out">Left out</button><button value="right out">Right out</button>
      <button value="lid open">Lid open</button><button value="closed">Closed</button>
    </div>
    <h2>Preview</h2>
    <div class="row"><button id="theme">Light mode</button><button id="battery" aria-pressed="false">Low battery</button></div>
    <footer><button id="show" class="on">Show menu</button><button id="reset">Reset</button></footer>`;

  const show = () => { if (!qt.shell.menu) qt.cli('--show-menu'); };
  const places = controls.querySelectorAll('#places button');
  const battery = controls.querySelector('#battery');
  const theme = controls.querySelector('#theme');
  function pose(place) {
    for (const b of places) b.setAttribute('aria-pressed', b.classList.toggle('on', b.value === place));
    const low = battery.classList.contains('on');
    qt.bt.setBattery(airpods.name, { left: 60, right: low ? 10 : 50, case: place === 'out' ? null : 80, caseCharging: place === 'closed' });
    qt.bt.setPods(airpods.name, { state: place });
    show();
  }
  for (const b of places) b.onclick = () => pose(b.value);
  battery.onclick = () => {
    battery.setAttribute('aria-pressed', battery.classList.toggle('on'));
    pose(airpods.pods.state);
  };
  theme.onclick = async () => {
    qt.shell.endMenu();
    const light = qt.shell.o.theme === 'dark';
    qt.setTheme(light ? 'light' : 'dark');
    theme.textContent = light ? 'Dark mode' : 'Light mode';
    await qt.advance(100); // let the simulator deliver WM_SETTINGCHANGE before reopening
    show();
  };
  controls.querySelector('#show').onclick = show;
  controls.querySelector('#reset').onclick = () => location.reload();
  await qt.waitFor(s => s.app.watching);
  pose('out');
  qt.setMode('realtime');
}

export async function openPopup({ headless = false } = {}) {
  const session = await Session.open({ screen: '960x480', connected: true, headless, cursor: false });
  session.page.on('load', () => session.eval(setup));
  await session.eval(setup);
  return session;
}

if (import.meta.main) {
  const session = await openPopup();
  console.log('QuickTooth popup preview open. Close the window to finish.');
  await session.page.waitForEvent('close', { timeout: 0 });
  await session.close();
}
