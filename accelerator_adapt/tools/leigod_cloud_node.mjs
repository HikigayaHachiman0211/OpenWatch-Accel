#!/usr/bin/env node
// Acquire short-lived Leigod node credentials from the signed-in desktop session.
// The account token is read from the client's current local request log and is
// never printed. Node credentials go only to stdout for the controller to store
// in its private state file.
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import { fileURLToPath } from 'node:url';

const CLIENT_VERSION = '11.3.3.2';
const ENGINE_VERSION = '2.1.26.2';
// Leigod's Overwatch products: international (2456) and China domestic (2662).
// Verified area IDs from pc_leigod2025v11301_game_list_zh_CN_1.json.
const GAME_ID = 2456;
export const REGIONS = {
  sh:  { gameId: 2662, areaId: 4525, label: '国服上海', keywords: ['国服', '上海', '广州', '北京', 'BGP'], preferredLineId: 22, preferTencent: true },
  cn:  { gameId: 2662, areaId: 4525, label: '国服',     keywords: ['国服', '广州', '上海', '北京', 'BGP'], preferredLineId: null, preferTencent: true },
  sg:  { gameId: 2456, areaId: 4090, label: '新加坡服', keywords: ['新加坡'], preferredLineId: 399 },
  na:  { gameId: 2456, areaId: 4086, label: '美服',     keywords: ['美', '北美', '洛杉矶', '达拉斯', '芝加哥', '纽约', '硅谷'], preferredLineId: null },
  eu:  { gameId: 2456, areaId: 4092, label: '欧服',     keywords: ['欧', '法兰克福', '德国', '英国', '伦敦', '巴黎', '荷兰'], preferredLineId: null },
  oce: { gameId: 2456, areaId: 5503, label: '澳服',     keywords: ['澳', '悉尼', '大洋洲'], preferredLineId: null },
  kr:  { gameId: 2456, areaId: 4088, label: '韩服',     keywords: ['韩', '首尔'], preferredLineId: null },
  jp:  { gameId: 2456, areaId: 4089, label: '日服',     keywords: ['日', '东京', '大阪'], preferredLineId: null },
  tw:  { gameId: 2456, areaId: 4091, label: '中国台服', keywords: ['台', '台北'], preferredLineId: null },
};
const DEFAULT_REGION = 'sg';

const CN_EXIT_BY_PROVINCE = {
  // East China -> Shanghai BGP
  SH: 'SH', JS: 'SH', ZJ: 'SH', AH: 'SH', FJ: 'SH', JX: 'SH',
  // South & Southwest China -> Guangzhou BGP
  GD: 'GD', GX: 'GD', HI: 'GD', HN: 'GD', GZ: 'GD', YN: 'GD', SC: 'GD', CQ: 'GD', HK: 'GD', MO: 'GD',
  // North, Central-North, Northeast & Northwest -> Beijing BGP
  BJ: 'BJ', TJ: 'BJ', HE: 'BJ', SX: 'BJ', NM: 'BJ', LN: 'BJ', JL: 'BJ', HL: 'BJ',
  SD: 'BJ', HA: 'BJ', HB: 'SH', SN: 'BJ', GS: 'BJ', QH: 'BJ', NX: 'BJ', XJ: 'BJ', XZ: 'BJ',
};

function desiredDomesticExit(regionKey, provinceCode) {
  const prov = String(provinceCode || '').trim().toUpperCase();
  if (prov && CN_EXIT_BY_PROVINCE[prov]) {
    // For Shanghai Tencent Cloud server, East/Central provinces route directly via SH.
    return CN_EXIT_BY_PROVINCE[prov];
  }
  return regionKey === 'sh' ? 'SH' : '';
}

function findDefaultLogDir() {
  if (process.env.LEIGOD_LOG_DIR && fs.existsSync(process.env.LEIGOD_LOG_DIR)) {
    return process.env.LEIGOD_LOG_DIR;
  }
  const candidates = [];
  const envs = [process.env['ProgramFiles(x86)'], process.env.ProgramFiles, process.env.LOCALAPPDATA];
  const rels = [
    path.join('LeiGod_Acc', 'resources', 'llogs'),
    path.join('LeiGod', 'resources', 'llogs'),
    path.join('雷神加速器', 'resources', 'llogs'),
  ];
  for (const base of envs) {
    if (!base) continue;
    for (const rel of rels) candidates.push(path.join(base, rel));
  }
  for (const drive of ['C:', 'D:', 'E:', 'F:', 'G:']) {
    for (const rel of rels) {
      candidates.push(path.join(drive + '\\', rel));
      candidates.push(path.join(drive + '\\', 'Program Files (x86)', rel));
      candidates.push(path.join(drive + '\\', 'Program Files', rel));
    }
  }
  for (const dir of candidates) {
    try {
      if (fs.statSync(dir).isDirectory()) return dir;
    } catch { }
  }
  return candidates[0] || 'C:\\Program Files (x86)\\LeiGod_Acc\\resources\\llogs';
}

export function encryptJson(value) {
  const compressed = zlib.deflateSync(Buffer.from(JSON.stringify(value), 'utf8'));
  const key = Buffer.from('abc');
  const s = Array.from({ length: 256 }, (_, i) => i);
  let j = 0;
  for (let i = 0; i < 256; i++) {
    j = (j + s[i] + key[i % key.length]) & 255;
    [s[i], s[j]] = [s[j], s[i]];
  }
  const out = Buffer.alloc(compressed.length);
  let i = 0;
  j = 0;
  for (let n = 0; n < compressed.length; n++) {
    i = (i + 1) & 255;
    j = (j + s[i]) & 255;
    [s[i], s[j]] = [s[j], s[i]];
    out[n] = compressed[n] ^ s[(s[i] + s[j]) & 255];
  }
  return out.toString('base64');
}

export function decryptJson(body) {
  const b = Buffer.from(body.trim(), 'base64');
  const key = Buffer.from('abc');
  const s = Array.from({ length: 256 }, (_, i) => i);
  let j = 0;
  for (let i = 0; i < 256; i++) {
    j = (j + s[i] + key[i % key.length]) & 255;
    [s[i], s[j]] = [s[j], s[i]];
  }
  let i = 0;
  j = 0;
  for (let n = 0; n < b.length; n++) {
    i = (i + 1) & 255;
    j = (j + s[i]) & 255;
    [s[i], s[j]] = [s[j], s[i]];
    b[n] ^= s[(s[i] + s[j]) & 255];
  }
  const text = zlib.inflateSync(b).toString('utf8');
  const split = text.indexOf('\r\n\r\n');
  return JSON.parse(split >= 0 ? text.slice(split + 4) : text);
}

export function readSessionContext(logDir = process.env.LEIGOD_LOG_DIR || findDefaultLogDir()) {
  if (typeof logDir === 'string') {
    logDir = logDir.trim().replace(/^"+|"+$/g, '');
    if (logDir && fs.existsSync(logDir) && !fs.statSync(logDir).isDirectory()) {
      logDir = path.dirname(logDir);
    }
    const nested = logDir ? path.join(logDir, 'resources', 'llogs') : '';
    if (nested && fs.existsSync(nested)) logDir = nested;
  }
  let names;
  try {
    names = fs.readdirSync(logDir).filter(n => /^http.*\.log$/i.test(n));
  } catch {
    throw new Error(`LEIGOD_LOG_UNAVAILABLE: 找不到雷神 HTTP 日志目录（${logDir}）。请先安装并打开雷神加速器，或设置环境变量 LEIGOD_LOG_DIR`);
  }
  const files = names.map(n => {
    const p = path.join(logDir, n);
    return { p, mtime: fs.statSync(p).mtimeMs };
  }).sort((a, b) => b.mtime - a.mtime);
  for (const file of files) {
    let text;
    try { text = fs.readFileSync(file.p, 'utf8'); } catch { continue; }
    const matches = [...text.matchAll(/\[post\] "(https?:\/\/[^"]+\/client\/pause\/status\?[^"]+)"/g)];
    for (let i = matches.length - 1; i >= 0; i--) {
      let u;
      try { u = new URL(matches[i][1].replace(/&amp;/g, '&')); } catch { continue; }
      const token = u.searchParams.get('account_token');
      const hardwareId = u.searchParams.get('hardware_id');
      if (!token || !hardwareId) continue;
      return {
        account_token: token,
        hardware_id: hardwareId,
        province_code: u.searchParams.get('area_code') || '',
        province_name: u.searchParams.get('province') || '',
        city_name_cn: u.searchParams.get('city_name_cn') || '',
        isp: u.searchParams.get('isp') || '',
        locale: u.searchParams.get('locale') || 'zh_CN',
      };
    }
  }
  throw new Error('LEIGOD_LOG_TOKEN_MISSING: 日志中没有当前登录会话；请打开雷神并保持已登录状态');
}

function queryString(ctx, includeToken = true) {
  const p = new URLSearchParams({
    region_code: '1',
    os_type: '0', product_type: '0',
    src_channel: 'guanwang_nn',
    client_version: CLIENT_VERSION, engine_version: ENGINE_VERSION,
    hardware_id: ctx.hardware_id, locale: ctx.locale || 'zh_CN',
  });
  if (ctx.province_code) p.set('area_code', ctx.province_code);
  if (ctx.province_name) p.set('province', ctx.province_name);
  if (ctx.city_name_cn) p.set('city_name_cn', ctx.city_name_cn);
  if (ctx.isp) p.set('isp', ctx.isp);
  if (includeToken) p.set('account_token', ctx.account_token);
  return p.toString();
}

export async function apiPost(ctx, route, payload) {
  const url = `https://api1.leigod.com${route}?${queryString(ctx, true)}`;
  const body = encryptJson(payload);
  let res;
  let text = '';
  for (let attempt = 0; attempt < 2; attempt++) {
    try {
      res = await fetch(url, {
        method: 'POST', signal: AbortSignal.timeout(15000),
        headers: { 'Content-Type': 'text/plain; charset=utf-8',
          'User-Agent': 'Mozilla/5.0 (Windows NT 10.0; Win64; x64)' },
        body,
      });
    } catch {
      if (attempt === 0) { await new Promise(r => setTimeout(r, 800)); continue; }
      throw new Error(`LEIGOD_NETWORK_ERROR: ${route} 请求失败，请检查网络后重试`);
    }
    text = await res.text();
    if ([502, 503, 504, 522].includes(res.status) && attempt === 0) {
      await new Promise(r => setTimeout(r, 900));
      continue;
    }
    break;
  }
  if (!res.ok) throw new Error(`LEIGOD_HTTP_${res.status}: ${route} 返回 HTTP ${res.status}（雷神服务器临时波动，可稍后重试）`);
  try {
    return text.startsWith('{') ? JSON.parse(text) : decryptJson(text);
  } catch {
    throw new Error(`LEIGOD_BAD_RESPONSE: ${route} 返回内容无法解析`);
  }
}

function parseDelay(line) {
  const raw = line?.leigod_total_delay ?? line?.server_delays;
  const num = typeof raw === 'number' ? raw : Number.parseFloat(String(raw ?? ''));
  return Number.isFinite(num) && num >= 0 ? num : 99999;
}

export function chooseRegionLine(list, regionKey = DEFAULT_REGION, preferredId = null, lineType = 13, provinceCode = '') {
  const reg = REGIONS[regionKey] || REGIONS[DEFAULT_REGION];
  const unique = new Map();
  for (const l of list || []) {
    const id = Number(l.line_id);
    if (!(id > 0) || Number(l.is_backup_line || 0) === 1) continue;
    if (Number(l.line_type) !== Number(lineType)) continue;
    if (!unique.has(id)) unique.set(id, l);
  }
  const byId = id => unique.get(Number(id));
  if (preferredId && byId(preferredId)) return byId(preferredId);
  const matched = [...unique.values()].filter(l => {
    const text = String(l.line_title || l.line_exit || '');
    return reg.keywords.some(kw => text.includes(kw));
  });
  const pool = matched.length ? matched : [...unique.values()];
  if (!pool.length) return null;
  const tieId = reg.preferredLineId;
  const isDomestic = regionKey === 'cn' || regionKey === 'sh';
  const targetExit = isDomestic ? desiredDomesticExit(regionKey, provinceCode) : String(provinceCode || '').trim().toUpperCase();
  const preferTencent = Boolean(reg.preferTencent);
  const exitRank = line => {
    const ex = String(line.line_exit || '').toUpperCase();
    if (targetExit && ex === targetExit) return 0;
    if (regionKey === 'sh' && ex === 'SH') return 1;
    if (isDomestic && ex === 'GD') return 2;
    return 3;
  };
  const cloudRank = line => (preferTencent && String(line.line_title || '').includes('腾讯云')) ? 0 : 1;
  // Sort by lowest measured delay first; for China domestic lines with equal delay,
  // pick the nearest BGP ingress (GD/SH/BJ) and prefer Tencent Cloud BGP when targeting
  // the Shanghai Tencent Cloud server (150.158.106.142).
  return pool.sort((a, b) =>
    parseDelay(a) - parseDelay(b) ||
    exitRank(a) - exitRank(b) ||
    cloudRank(a) - cloudRank(b) ||
    (tieId && Number(a.line_id) === tieId ? -1 : tieId && Number(b.line_id) === tieId ? 1 : 0) ||
    Number(a.line_id) - Number(b.line_id)
  )[0];
}

export function chooseSingaporeLine(list, preferredId = null, lineType = 13) {
  return chooseRegionLine(list, 'sg', preferredId, lineType);
}

async function stopSdkSession(gameId = GAME_ID) {
  if (typeof WebSocket === 'undefined') return false;
  return await new Promise(resolve => {
    let settled = false;
    let ws;
    const finish = value => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      try { ws?.close(); } catch { }
      resolve(value);
    };
    const timer = setTimeout(() => finish(false), 1800);
    try {
      ws = new WebSocket('ws://127.0.0.1:10908');
      ws.onopen = () => ws.send(JSON.stringify({
        method: 100007,
        param: {
          game_id: gameId,
          _reason: { code: 10007, msg: '切换到内置 Mihomo TUN 适配器' },
          reason: { code: 10007, message: '切换到内置 Mihomo TUN 适配器' },
        },
        id: 73,
      }));
      ws.onmessage = ev => {
        try {
          const j = JSON.parse(String(ev.data));
          if (j.id === 73) finish(j.code === 200);
        } catch { }
      };
      ws.onerror = () => finish(false);
    } catch { finish(false); }
  });
}

export async function acquireNode(options = {}) {
  const regionKey = (options.region && REGIONS[options.region]) ? options.region : DEFAULT_REGION;
  const reg = REGIONS[regionKey];
  const targetGameId = reg.gameId || GAME_ID;
  const ctx = readSessionContext(options.logDir);
  if (!options.keepSdk) {
    const stopped = await stopSdkSession(targetGameId);
    if (stopped) await new Promise(r => setTimeout(r, 500));
  }
  const reqLineType = Number(options.lineType || 13);
  const listRes = await apiPost(ctx, '/client/linelist', {
    account_token: ctx.account_token, game_id: targetGameId, area_id: reg.areaId,
    os_type: 0, region_code: 1, province_code: ctx.province_code,
    isp: ctx.isp, client_version: CLIENT_VERSION,
    engine_version: ENGINE_VERSION, hardware_id: ctx.hardware_id,
  });
  if (!listRes || listRes.code !== 0) {
    throw new Error(`LEIGOD_LINELIST_FAILED: ${listRes?.code ?? 'unknown'} ${listRes?.msg || ''}`.trim());
  }
  let line = chooseRegionLine(listRes.data?.list, regionKey, options.lineId || null, reqLineType, ctx.province_code);
  // Some regions (e.g. EU/NA/OCE) may expose lines under a different line_type than 13.
  let chosenType = reqLineType;
  if (!line) {
    const fallbackTypes = [...new Set((listRes.data?.list || []).map(l => Number(l.line_type)).filter(t => t > 0 && t !== reqLineType))];
    for (const ft of fallbackTypes) {
      const candidate = chooseRegionLine(listRes.data?.list, regionKey, options.lineId || null, ft, ctx.province_code);
      if (candidate) { line = candidate; chosenType = ft; break; }
    }
  }
  if (!line) throw new Error(`LEIGOD_NO_LINE: 当前账号没有可用的${reg.label}线路`);
  const payload = {
    account_token: ctx.account_token, game_id: targetGameId, area_id: reg.areaId,
    line_id: Number(line.line_id), line_type: chosenType,
    os_type: 0, region_code: 1, client_version: CLIENT_VERSION,
    engine_version: ENGINE_VERSION, hardware_id: ctx.hardware_id,
  };
  let res = await apiPost(ctx, '/client/startacc', payload);
  if (res?.code === 400212) {
    const recovered = await apiPost(ctx, '/client/recover', {});
    if (!recovered || recovered.code !== 0) {
      throw new Error(`LEIGOD_RESUME_FAILED: ${recovered?.code ?? 'unknown'} ${recovered?.msg || ''}`.trim());
    }
    res = await apiPost(ctx, '/client/startacc', payload);
  }
  if (!res || res.code !== 0 || !res.data?.line_user || !res.data?.line_token || !res.data?.speed_ip) {
    throw new Error(`LEIGOD_START_FAILED: ${res?.code ?? 'unknown'} ${res?.msg || ''}`.trim());
  }
  const d = res.data;
  const spares = (d.spare_port_list || [])
    .filter(x => x && x.speed_ip)
    .map(x => `${x.speed_ip}:${Number(x.pc_port || 5438)}`);
  return {
    ip: d.speed_ip,
    port: Number(d.pc_port || 5438),
    user: d.line_user,
    token: d.line_token,
    spares,
    obtained_at: new Date().toISOString(),
    region: regionKey,
    area_id: reg.areaId,
    line_id: Number(line.line_id),
    line_title: String(line.line_title || ''),
    line_type: Number(line.line_type || payload.line_type),
  };
}

export async function pauseSession(options = {}) {
  const ctx = readSessionContext(options.logDir);
  const res = await apiPost(ctx, '/client/pause', {});
  return { ok: res?.code === 0 || res?.code === 400803, code: res?.code, msg: res?.msg || '' };
}

function selftest() {
  const sample = { message: 'OpenWatch', n: 2456 };
  const encrypted = encryptJson(sample);
  if (encrypted === JSON.stringify(sample)) throw new Error('encryption did not transform input');
  const key = Buffer.from('abc');
  const b = Buffer.from(encrypted, 'base64');
  const s = Array.from({ length: 256 }, (_, i) => i);
  let j = 0;
  for (let i = 0; i < 256; i++) { j = (j + s[i] + key[i % key.length]) & 255; [s[i], s[j]] = [s[j], s[i]]; }
  let i = 0; j = 0;
  for (let n = 0; n < b.length; n++) { i = (i + 1) & 255; j = (j + s[i]) & 255; [s[i], s[j]] = [s[j], s[i]]; b[n] ^= s[(s[i] + s[j]) & 255]; }
  const decoded = JSON.parse(zlib.inflateSync(b).toString('utf8'));
  if (decoded.message !== sample.message || decoded.n !== sample.n) throw new Error('roundtrip mismatch');
  const list = [
    { line_id: 913, line_title: '全区服备份', is_backup_line: 1, line_type: 13, server_delays: 1 },
    { line_id: 665, line_title: '广州-新加坡-电信', is_backup_line: 0, line_type: 13, server_delays: 34 },
    { line_id: 399, line_title: '广州-新加坡-BGP', is_backup_line: 0, line_type: 13, server_delays: 34 },
    { line_id: 399, line_title: 'duplicate mode', is_backup_line: 0, line_type: 0, server_delays: 999 },
  ];
  const picked = chooseSingaporeLine(list);
  if (Number(picked?.line_id) !== 399) throw new Error('tie-break line selection mismatch');
  const lowerDelayList = [
    { line_id: 399, line_title: '广州-新加坡-BGP', is_backup_line: 0, line_type: 13, server_delays: 52 },
    { line_id: 701, line_title: '广州-新加坡-电信', is_backup_line: 0, line_type: 13, server_delays: '26ms' },
  ];
  if (Number(chooseSingaporeLine(lowerDelayList)?.line_id) !== 701) throw new Error('lowest-delay selection mismatch');
  if (Number(chooseSingaporeLine(list, 665).line_id) !== 665) throw new Error('explicit line mismatch');
  const cnList = [
    { line_id: 21, line_exit: 'BJ', line_title: '国服-北京-BGP-华为云', is_backup_line: 0, line_type: 13, server_delays: 0 },
    { line_id: 22, line_exit: 'SH', line_title: '国服-上海-BGP-华为云', is_backup_line: 0, line_type: 13, server_delays: 0 },
    { line_id: 576, line_exit: 'GD', line_title: '国服-广州-BGP-华为云', is_backup_line: 0, line_type: 13, server_delays: 0 },
    { line_id: 800, line_exit: 'GD', line_title: '国服-广州-BGP-腾讯云', is_backup_line: 0, line_type: 13, server_delays: 0 },
  ];
  if (Number(chooseRegionLine(cnList, 'sh', null, 13, 'GD')?.line_id) !== 800) throw new Error('sh GD Tencent BGP mismatch');
  if (Number(chooseRegionLine(cnList, 'sh', null, 13, 'ZJ')?.line_id) !== 22) throw new Error('sh ZJ Shanghai BGP mismatch');
  if (Number(chooseRegionLine(cnList, 'sh', null, 13, '')?.line_id) !== 22) throw new Error('sh default Shanghai BGP mismatch');
  if (Number(chooseRegionLine(cnList, 'cn', null, 13, 'BJ')?.line_id) !== 21) throw new Error('cn BJ Beijing BGP mismatch');
  console.log('selftest ok: encryption roundtrip, Singapore delay-first, and Shanghai/CN BGP line selection');
}

async function main() {
  const args = process.argv.slice(2);
  const value = flag => {
    const i = args.indexOf(flag);
    return i >= 0 ? args[i + 1] : undefined;
  };
  if (args[0] === '--selftest') { selftest(); return; }
  if (args[0] === '--pause') {
    console.log(JSON.stringify(await pauseSession({ logDir: value('--log-dir') })));
    return;
  }
  const node = await acquireNode({
    region: value('--region') || DEFAULT_REGION,
    lineId: value('--line-id') ? Number(value('--line-id')) : null,
    lineType: Number(value('--line-type') || 13),
    keepSdk: args.includes('--keep-sdk'),
    logDir: value('--log-dir'),
  });
  console.log(JSON.stringify(node));
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch(e => {
    process.stderr.write(`${e.message}\n`);
    process.exitCode = 1;
  });
}
