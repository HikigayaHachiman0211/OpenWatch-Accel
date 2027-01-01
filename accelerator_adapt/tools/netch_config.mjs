#!/usr/bin/env node
// Install/validate OpenWatch's localhost-only upstreams in Netch's own settings.
// Existing subscriptions, nodes, and scenes are preserved. Never print settings.json.
import fs from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const defaultRoot = path.resolve(here, '..', '..', 'Netch');

function option(name, fallback) {
  const index = process.argv.indexOf(name);
  return index >= 0 && index + 1 < process.argv.length ? process.argv[index + 1] : fallback;
}

const action = option('--action', 'status');
const root = path.resolve(option('--root', defaultRoot));
const oopzPort = Number(option('--oopz-port', '7897')) || 7897;
const settingsPath = path.join(root, 'data', 'settings.json');

const definitions = [
  {
    key: 'uu',
    nodeId: '0a1b2c3d4e5f46718a9b0c1d2e3f4a51',
    sceneId: '0a1b2c3d4e5f46718a9b0c1d2e3f4a61',
    marker: 'OpenWatch-local-uu-v1',
    nodeRemarks: 'OpenWatch 本地 - UU (TCP)',
    sceneName: 'OpenWatch Netch - UU (TCP)',
    port: 17895,
    udp: false,
    hotkey: 'Ctrl+Alt+Shift+F9',
    modeFile: 'OpenWatch Netch - UU (TCP).json',
    modeRemark: { 'zh-CN': 'OpenWatch 守望先锋1 - UU（Netch 前端，仅 TCP）', en: 'OpenWatch OW1 - UU (Netch frontend, TCP only)' }
  },
  {
    key: 'leigod',
    nodeId: '0a1b2c3d4e5f46718a9b0c1d2e3f4a52',
    sceneId: '0a1b2c3d4e5f46718a9b0c1d2e3f4a62',
    marker: 'OpenWatch-local-leigod-v1',
    nodeRemarks: 'OpenWatch 本地 - 雷神 (TCP+UDP)',
    sceneName: 'OpenWatch Netch - Leigod (TCP+UDP)',
    port: 17894,
    udp: true,
    hotkey: 'Ctrl+Alt+Shift+F10',
    modeFile: 'OpenWatch Netch - Leigod (TCP+UDP).json',
    modeRemark: { 'zh-CN': 'OpenWatch 守望先锋1 - 雷神（Netch 前端，TCP+UDP）', en: 'OpenWatch OW1 - Leigod (Netch frontend, TCP+UDP)' }
  }
];

const oopzNodeDef = {
  nodeId: '0a1b2c3d4e5f46718a9b0c1d2e3f4a53',
  marker: 'OpenWatch-local-oopz-clash-v1',
  nodeRemarks: `OpenWatch 本地 - OOPZ (Clash ${oopzPort})`,
  port: oopzPort,
  udp: true,
  modeFile: 'OOPZ (Clash 7897).json'
};

const comboSceneDefs = [
  {
    key: 'uu_oopz',
    sceneId: '0a1b2c3d4e5f46718a9b0c1d2e3f4a63',
    sceneName: 'UU线路 + OOPZ加速 + OpenWatch',
    serverId: '0a1b2c3d4e5f46718a9b0c1d2e3f4a51',
    primaryModeFile: 'OpenWatch Netch - UU (TCP).json',
    oopzModeFile: oopzNodeDef.modeFile,
    oopzServerId: oopzNodeDef.nodeId,
    hotkey: 'Ctrl+Alt+Shift+F11'
  },
  {
    key: 'leigod_oopz',
    sceneId: '0a1b2c3d4e5f46718a9b0c1d2e3f4a64',
    sceneName: '雷神线路 + OOPZ加速 + OpenWatch',
    serverId: '0a1b2c3d4e5f46718a9b0c1d2e3f4a52',
    primaryModeFile: 'OpenWatch Netch - Leigod (TCP+UDP).json',
    oopzModeFile: oopzNodeDef.modeFile,
    oopzServerId: oopzNodeDef.nodeId,
    hotkey: 'Ctrl+Alt+Shift+F12'
  }
];

function modeId(file) { return `Game\\${file}`; }
function modePath(file) { return path.join(root, 'mode', 'Game', file); }

function readJson(file) {
  const text = fs.readFileSync(file, 'utf8').replace(/^\uFEFF/, '');
  return JSON.parse(text);
}

function stable(value) {
  if (Array.isArray(value)) return value.map(stable);
  if (value && typeof value === 'object') {
    return Object.fromEntries(Object.keys(value).sort().map(key => [key, stable(value[key])]));
  }
  return value;
}
const same = (a, b) => JSON.stringify(stable(a)) === JSON.stringify(stable(b));

function writeAtomic(file, text) {
  const temp = `${file}.openwatch-${process.pid}.tmp`;
  try {
    fs.writeFileSync(temp, text, 'utf8');
    fs.renameSync(temp, file);
  } finally {
    try { fs.unlinkSync(temp); } catch {}
  }
}

function makeNode(def) {
  return {
    ConfigType: 'SOCKS',
    Id: def.nodeId,
    Group: def.marker,
    ConfigVersion: 3,
    IsSub: false,
    DisplayLog: false,
    Remarks: def.nodeRemarks,
    Address: '127.0.0.1',
    Port: def.port,
    Password: '',
    Username: '',
    Network: 'tcp',
    HeaderType: 'none',
    // Netch adds these defaults when it saves its settings. Include them in
    // the expected form so a running instance's canonical rewrite still
    // validates as our node instead of being mistaken for a missing scene.
    Alpn: '',
    ProtoExtra: { Udp: def.udp, Uot: false, Obfs: 'none' },
    Rate: 1
  };
}

function makeMode(def, base) {
  const mode = structuredClone(base);
  mode.type = 'ProcessMode';
  mode.remark = def.modeRemark;
  mode.handle = ['OpenWatchLauncher\\.exe', 'Overwatch\\.exe'];
  mode.filterTCP = true;
  mode.filterParent = true;
  mode.filterIntranet = true;
  mode.filterLoopback = false;
  mode.dnsProxy = def.udp;
  mode.filterDNS = def.udp;
  mode.filterUDP = def.udp;
  mode.filterICMP = def.udp;
  if (!def.udp) mode.dnsHost = '1.1.1.1:53';
  return mode;
}

function makeScene(def) {
  return {
    Id: def.sceneId,
    Name: def.sceneName,
    Icon: 'gamepad',
    ModeId: modeId(def.modeFile),
    ModeIds: [modeId(def.modeFile)],
    ServerId: def.nodeId,
    ModeRoutes: {},
    PinnedToTray: false,
    Hotkey: def.hotkey,
    LastUsed: new Date().toISOString()
  };
}

function makeComboScene(def) {
  const pMode = modeId(def.primaryModeFile);
  const oMode = modeId(def.oopzModeFile);
  return {
    Id: def.sceneId,
    Name: def.sceneName,
    Icon: 'gamepad',
    ModeId: pMode,
    ModeIds: [pMode, oMode],
    ServerId: def.serverId,
    ModeRoutes: {
      [oMode]: {
        Default: {
          ServerId: def.oopzServerId,
          PreProxyServerId: null
        }
      }
    },
    PinnedToTray: false,
    Hotkey: def.hotkey,
    LastUsed: new Date().toISOString()
  };
}

function inspect(settings) {
  if (!settings || !Array.isArray(settings.Server) || !Array.isArray(settings.Scenes)) {
    throw new Error('Netch settings must contain Server and Scenes arrays');
  }
  const baseResults = definitions.map(def => {
    const node = settings.Server.find(item => item.Id === def.nodeId);
    const scene = settings.Scenes.find(item => item.Id === def.sceneId);
    const modeFile = modePath(def.modeFile);
    let modeOk = false;
    if (fs.existsSync(modeFile)) {
      try {
        const mode = readJson(modeFile);
        modeOk = mode.type === 'ProcessMode' && mode.filterTCP === true &&
          mode.filterUDP === def.udp && mode.filterDNS === def.udp &&
          Array.isArray(mode.handle) && mode.handle.includes('Overwatch\\.exe');
      } catch {}
    }
    return {
      key: def.key,
      name: def.sceneName,
      hotkey: def.hotkey,
      modeId: modeId(def.modeFile),
      nodePresent: Boolean(node),
      nodeExpected: node ? same(node, makeNode(def)) : false,
      scenePresent: Boolean(scene),
      sceneExpected: scene ? same(scene, { ...makeScene(def), LastUsed: scene.LastUsed }) : false,
      modePresent: fs.existsSync(modeFile),
      modeOk
    };
  });

  const oopzNode = settings.Server.find(item => item.Id === oopzNodeDef.nodeId);
  const oopzModeFile = modePath(oopzNodeDef.modeFile);
  let oopzModeOk = false;
  if (fs.existsSync(oopzModeFile)) {
    try {
      const m = readJson(oopzModeFile);
      oopzModeOk = m.type === 'ProcessMode' && m.filterTCP === true &&
        Array.isArray(m.handle) && m.handle.includes('oopz\\.exe');
    } catch {}
  }
  const comboResults = comboSceneDefs.map(def => {
    const scene = settings.Scenes.find(item => item.Id === def.sceneId);
    return {
      key: def.key,
      name: def.sceneName,
      hotkey: def.hotkey,
      modeId: `${modeId(def.primaryModeFile)} + ${modeId(def.oopzModeFile)}`,
      nodePresent: Boolean(oopzNode),
      nodeExpected: oopzNode ? same(oopzNode, makeNode(oopzNodeDef)) : false,
      scenePresent: Boolean(scene),
      sceneExpected: scene ? same(scene, { ...makeComboScene(def), LastUsed: scene.LastUsed }) : false,
      modePresent: fs.existsSync(oopzModeFile),
      modeOk: oopzModeOk
    };
  });
  return [...baseResults, ...comboResults];
}

function summarize(results) {
  const configured = results.every(item =>
    item.nodePresent && item.nodeExpected && item.scenePresent && item.sceneExpected && item.modeOk);
  return {
    configured,
    nodes: results.every(item => item.nodePresent),
    scenes: results.every(item => item.scenePresent),
    modes: results.every(item => item.modeOk),
    items: results
  };
}

if (!['install', 'status'].includes(action)) {
  console.error('usage: netch_config.mjs --action install|status [--root PATH]');
  process.exit(2);
}

try {
  const settings = readJson(settingsPath);
  let results = inspect(settings);
  if (action === 'status') {
    console.log(JSON.stringify({ root, ...summarize(results) }, null, 2));
    process.exit(summarize(results).configured ? 0 : 1);
  }

  const baseModePath = modePath('OpenWatch (OW1).json');
  if (!fs.existsSync(baseModePath)) throw new Error(`base OpenWatch mode is missing: ${baseModePath}`);
  const baseMode = readJson(baseModePath);
  let changed = false;

  for (const def of definitions) {
    const desiredNode = makeNode(def);
    const nodeIndex = settings.Server.findIndex(item => item.Id === def.nodeId);
    if (nodeIndex >= 0) {
      if (!same(settings.Server[nodeIndex], desiredNode)) {
        settings.Server[nodeIndex] = desiredNode;
        changed = true;
      }
    } else {
      settings.Server.push(desiredNode);
      changed = true;
    }

    const desiredModeText = JSON.stringify(makeMode(def, baseMode), null, 2) + '\n';
    const currentModeText = fs.existsSync(modePath(def.modeFile)) ? fs.readFileSync(modePath(def.modeFile), 'utf8') : '';
    if (currentModeText !== desiredModeText) {
      writeAtomic(modePath(def.modeFile), desiredModeText);
      changed = true;
    }

    const sceneIndex = settings.Scenes.findIndex(item => item.Id === def.sceneId);
    if (sceneIndex >= 0) {
      const nextScene = makeScene(def);
      const current = settings.Scenes[sceneIndex];
      nextScene.LastUsed = current.LastUsed ?? nextScene.LastUsed;
      if (!same(current, nextScene)) {
        settings.Scenes[sceneIndex] = nextScene;
        changed = true;
      }
    } else {
      settings.Scenes.push(makeScene(def));
      changed = true;
    }
  }

  // Install dedicated local Clash Verge node for OOPZ voice & both combo scenes.
  const desiredOopzNode = makeNode(oopzNodeDef);
  const oopzNodeIdx = settings.Server.findIndex(item => item.Id === oopzNodeDef.nodeId);
  if (oopzNodeIdx >= 0) {
    if (!same(settings.Server[oopzNodeIdx], desiredOopzNode)) {
      settings.Server[oopzNodeIdx] = desiredOopzNode;
      changed = true;
    }
  } else {
    settings.Server.push(desiredOopzNode);
    changed = true;
  }

  for (const def of comboSceneDefs) {
    const nextScene = makeComboScene(def);
    const idx = settings.Scenes.findIndex(item => item.Id === def.sceneId);
    if (idx >= 0) {
      nextScene.LastUsed = settings.Scenes[idx].LastUsed ?? nextScene.LastUsed;
      if (!same(settings.Scenes[idx], nextScene)) {
        settings.Scenes[idx] = nextScene;
        changed = true;
      }
    } else {
      settings.Scenes.push(nextScene);
      changed = true;
    }
  }

  if (changed) {
    const backupDir = path.join(root, 'data', 'openwatch-backups');
    const backup = path.join(backupDir, 'settings.before-openwatch.json');
    if (!fs.existsSync(backup)) {
      fs.mkdirSync(backupDir, { recursive: true });
      fs.copyFileSync(settingsPath, backup, fs.constants.COPYFILE_EXCL);
    }
    writeAtomic(settingsPath, JSON.stringify(settings, null, 2) + '\n');
  }
  results = inspect(readJson(settingsPath));
  const summary = summarize(results);
  if (!summary.configured) throw new Error('Netch configuration verification failed after writing');
  console.log(JSON.stringify({ root, changed, backupCreated: changed && fs.existsSync(path.join(root, 'data', 'openwatch-backups', 'settings.before-openwatch.json')), ...summary }, null, 2));
} catch (error) {
  console.error(`netch_config: ${error.message}`);
  process.exit(1);
}
