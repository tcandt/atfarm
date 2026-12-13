#!/usr/bin/env python3
"""
ATFarm KHT2M Thread-Safe Native Game API Bridge (Runtime RAM Only — Zero Disk Patch).

Hooks `KCoreShell::Breathe` (RVA 0x0096B510) on the game's main thread so every
`KCoreShell::OperationRequest` (vtable+0x34, RVA 0x00958FB0) and
`KCoreShell::TeamOperation` (vtable+0x44, RVA 0x0096BC80) call executes safely
inside the game's own Breathe tick without cross-thread race conditions.

Supports:
  - One-shot CLI execution (`--op level_up | alloc_stat | team_create | team_invite | team_apply | friend_add | scan_players | status`)
  - Persistent newline-delimited JSON-RPC server (`--serve`) for Rust `LiveNativeBridgeClient`
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
import time
from pathlib import Path
from typing import Any

PKG = "com.tepaylink.kiemhieptinh2mobile"
DEFAULT_FRIDA_PORT = 27042

FRIDA_AGENT_JS = r"""
'use strict';

const RVA_G_CORE_SHELL   = 0x01AF6084;
const RVA_KUI_MSGSEL_SELF = 0x01B12B28;
const RVA_BREATHE        = 0x0096B510;
const RVA_OP_REQUEST     = 0x00958FB0;
const RVA_SKILL_OPERATION = 0x0095A1B0;
const RVA_TEAM_OPERATION = 0x0096BC80;
const RVA_SET_PK_STATE   = 0x008277D0;
const RVA_EXEC_CLIENT_SCRIPT = 0x00C56CB0;

const mod = Process.findModuleByName('libMyGame.so');
if (!mod) {
  throw new Error('libMyGame.so not loaded in target process');
}
const base = mod.base;
const breatheAddr = base.add(RVA_BREATHE);
const opReqFn = new NativeFunction(base.add(RVA_OP_REQUEST), 'int', ['pointer', 'uint', 'pointer', 'int']);
const opReq0CFn = new NativeFunction(base.add(0x009646C0), 'int', ['pointer', 'uint', 'pointer', 'int']);
// B10 native/pattern-KUiMsgSel_CloseWindowS.asm: static singleton, cdecl bool
// at [entry esp+4]. Zero follows vtable+0x38 (hide); nonzero destroys the window.
const closeMsgSelFn = new NativeFunction(base.add(0x00B692B0), 'void', ['int']);
// CommonHandler.GameMoveTo root.64; B10-A descriptor + native witness.
const pathFinderGetOptionFn = new NativeFunction(base.add(0x009E1FC0), 'int', []);
const skillOpFn = new NativeFunction(base.add(RVA_SKILL_OPERATION), 'int', ['pointer', 'uint', 'int', 'int']);
const teamOpFn = new NativeFunction(base.add(RVA_TEAM_OPERATION), 'int', ['pointer', 'uint', 'pointer', 'int']);
const setPkStateFn = new NativeFunction(base.add(RVA_SET_PK_STATE), 'void', ['pointer', 'int', 'int']);
// Verified static caller 0x009F9719 / 0x00B8E8E2: ExecuteClientScript("ActionPoint('<tcvn3>')")
const execClientScriptFn = new NativeFunction(base.add(RVA_EXEC_CLIENT_SCRIPT), 'int', ['pointer']);
// ELF32 i386 SysV __cdecl; self and all arguments are on the stack.
const sendNpcCommandFn = new NativeFunction(base.add(0x00948F20), 'void',
  ['pointer', 'int', 'uint', 'int', 'int', 'int', 'int', 'int', 'int']);
// Same command guard called by SendCommand at 0x0094908E..0x009490A1.
const canNpcCommandFn = new NativeFunction(base.add(0x009496A0), 'int', ['pointer', 'int']);

const pendingQueue = [];
let breatheTicks = 0;
let lastMainThreadId = 0;
let lastSelectedNpcIndex = 0;
let lastSelectedNpcId = 0;
let lastAutoMoveKey = '';
let lastAutoMoveMap = 0;
let lastAutoMoveX = 0;
let lastAutoMoveY = 0;
let lastAutoMoveAt = 0;
let silentLevelUpConfirmUntilMs = 0;
let lastCombatCastAt = 0;
let lastCombatCastTarget = 0;

function physicalSkill(manager, skillId) {
  let node = manager.add(0x28C).readPointer();
  for (let depth = 0; depth < 32 && !node.isNull(); depth++) {
    const key = node.add(0x10).readU32();
    if (key === skillId) {
      const row = node.add(0x14).readU32();
      if (!row || row > 65535) return null;
      const descriptor = manager.add(0x58).readPointer().add(row * 68);
      const object = manager.add(0x5C).readPointer().add(row * 4).readPointer();
      return { style: descriptor.add(36).readS32(), object };
    }
    node = node.add(skillId < key ? 0 : 4).readPointer();
  }
  return null;
}

function selfNpcFromPool(coreShell, player) {
  const pool = coreShell.add(0x273684).readPointer();
  if (pool.isNull() || player.isNull()) throw new Error('Self roots unavailable');
  const cap = pool.add(4).readS32(), index = player.add(0x9C).readS32();
  const table = pool.readPointer();
  if (cap <= 0 || cap > 4096 || index < 0 || index >= cap || table.isNull())
    throw new Error('Self pool/index rejected');
  const npc = table.add(index*4).readPointer();
  if (npc.isNull()) throw new Error('Self NPC is null');
  return npc;
}

function msgselIdentity(msgSel) {
  const style = msgSel.add(4).readU32();
  if ((style & 0x80000000) === 0) throw new Error('MSGSEL_CLOSED');
  const begin = msgSel.add(0x33F8).readU32(), end = msgSel.add(0x33FC).readU32();
  const cap = msgSel.add(0x3400).readU32(), size = end - begin;
  const page = msgSel.add(0x3444).readS32(), uparam = msgSel.add(0x33D0).readU32();
  if (begin < 65536 || size <= 0 || size > 9*12 || size % 12 || end > cap || page < 0)
    throw new Error('MSGSEL_VECTOR_INVALID');
  const options = [];
  for (let i=0; i<size/12; i++) {
    const row = ptr(begin+i*12), tag = row.readU8();
    const len = tag & 1 ? row.add(4).readU32() : tag >> 1;
    const text = tag & 1 ? row.add(8).readPointer() : row.add(1);
    if (!len || len > 0x1B0 || (!(tag & 1) && len > 10) || text.isNull())
      throw new Error('MSGSEL_STRING_INVALID');
    const bytes = new Uint8Array(text.readByteArray(len));
    if (bytes.some(b=>b===0)) throw new Error('MSGSEL_STRING_NUL');
    options.push(Array.from(bytes,b=>b.toString(16).padStart(2,'0')).join(''));
  }
  if (msgSel.add(4).readU32() !== style || msgSel.add(0x3444).readS32() !== page
      || msgSel.add(0x33F8).readU32() !== begin || msgSel.add(0x33FC).readU32() !== end
      || msgSel.add(0x33D0).readU32() !== uparam) throw new Error('MSGSEL_CHANGED');
  return {style,page,uparam,option_hex:options};
}

function closeAnsweredMsgSel(msgSel, answered) {
  const current = base.add(RVA_KUI_MSGSEL_SELF).readPointer();
  if (!current.equals(msgSel) || (msgSel.add(4).readU32() & 0x80000000) === 0)
    return;
  const live = msgselIdentity(msgSel);
  // A synchronous response may already own a different page. Never hide it.
  if (live.page !== answered.page || live.uparam !== answered.uparam
      || JSON.stringify(live.option_hex) !== JSON.stringify(answered.option_hex))
    return;
  closeMsgSelFn(0);
  if ((msgSel.add(4).readU32() & 0x80000000) !== 0)
    throw new Error('MSGSEL_CLOSE_UNCONFIRMED');
}

function matchesLevelUpConfirmBytes(rawBytes) {
  if (!rawBytes || rawBytes.length < 4) return false;
  // TCVN3: "tăng cấp" -> [0x74, 0xa8, 0x6e, 0x67, 0x20, 0x63, 0xca, 0x70]
  // TCVN3: "Xác nhận" -> [0x58, 0xb8, 0x63, 0x20, 0x6e, 0x68, 0xcb, 0x6e]
  // TCVN3: "Đồng ý"   -> [0xa7, 0xe5, 0x6e, 0x67, 0x20, 0xfd]
  const patterns = [
    [0x74, 0xa8, 0x6e, 0x67, 0x20, 0x63, 0xca, 0x70],
    [0x58, 0xb8, 0x63, 0x20, 0x6e, 0x68, 0xcb, 0x6e],
    [0xa7, 0xe5, 0x6e, 0x67, 0x20, 0xfd],
  ];
  for (const pat of patterns) {
    if (rawBytes.length < pat.length) continue;
    outer: for (let i = 0; i <= rawBytes.length - pat.length; i++) {
      for (let j = 0; j < pat.length; j++) {
        if (rawBytes[i + j] !== pat[j]) continue outer;
      }
      return true;
    }
  }
  // UTF-8 fallback check
  let ascii = '';
  for (let i = 0; i < rawBytes.length && rawBytes[i] !== 0; i++) {
    if (rawBytes[i] >= 32 && rawBytes[i] < 127) ascii += String.fromCharCode(rawBytes[i]).toLowerCase();
  }
  return ascii.indexOf('tang cap') >= 0 || ascii.indexOf('xac nhan') >= 0;
}

function trySilentConfirmLevelUpMsgSel(coreShell) {
  if (!silentLevelUpConfirmUntilMs || Date.now() > silentLevelUpConfirmUntilMs) {
    silentLevelUpConfirmUntilMs = 0;
    return false;
  }
  try {
    const msgSel = base.add(RVA_KUI_MSGSEL_SELF).readPointer();
    if (msgSel.isNull()) return false;
    const style = msgSel.add(0x04).readU32();
    if ((style & 0x80000000) === 0) return false;
    const count = msgSel.add(0x70C).readU32();
    if (count === 0 || count > 8) return false;
    for (let i = 0; i < count; i++) {
      const optBytes = new Uint8Array(msgSel.add(0x2088 + i * 0x1BC).readByteArray(96));
      if (matchesLevelUpConfirmBytes(optBytes)) {
        const uParam = msgSel.add(0x33D0).readU32();
        opReq0CFn(coreShell, 0x15, ptr(uParam), i);
        // Hide KUiMsgSel immediately in the same Breathe frame so no popup hangs on screen
        msgSel.add(0x04).writeU32((style & 0x7FFFFFFF) >>> 0);
        silentLevelUpConfirmUntilMs = 0;
        return true;
      }
    }
  } catch (_e) {}
  return false;
}

function normalizeBurst(req) {
  const repeats = Math.max(1, Math.min(3, (req.repeats | 0) || 1));
  const isPickup = req.op === 'pickup_burst';
  const minInterval = isPickup ? 100 : 150;
  const maxInterval = isPickup ? 150 : 249;
  let intervalMs = Math.max(minInterval, Math.min(maxInterval, (req.interval_ms | 0) || minInterval));
  if (repeats > 1) intervalMs = Math.min(intervalMs, Math.floor(499 / (repeats - 1)));
  return { repeats, intervalMs };
}

function burstStepRequest(req) {
  const step = Object.assign({}, req);
  step.op = req.op === 'pickup_burst' ? 'pickup_obj' : 'basic_attack';
  return step;
}

function readNpcRawNameAndId(coreShell, npcIndex) {
  try {
    const npcPool = coreShell.add(0x273684).readPointer();
    if (npcPool.isNull()) return null;
    const cap = npcPool.add(4).readS32();
    if (npcIndex < 0 || npcIndex >= cap) return null;
    const tbl = npcPool.readPointer();
    if (tbl.isNull()) return null;
    const npc = tbl.add(npcIndex * 4).readPointer();
    if (npc.isNull()) return null;
    const dwId = npc.add(4).readU32();
    const rawName = npc.add(0x44).readByteArray(64);
    return { dwId, rawName: new Uint8Array(rawName) };
  } catch (e) {
    return null;
  }
}

function writeCStringBytes(buf, maxLen, str, rawBytes) {
  // Zero-fill first
  const zeros = new Uint8Array(maxLen);
  buf.writeByteArray(zeros.buffer);
  if (rawBytes && rawBytes.length > 0) {
    const n = Math.min(rawBytes.length, maxLen - 1);
    const slice = rawBytes.slice(0, n);
    buf.writeByteArray(slice.buffer);
    buf.add(n).writeU8(0);
    return;
  }
  if (str && str.length > 0) {
    buf.writeUtf8String(str.slice(0, maxLen - 1));
  }
}

function executeOnMainThread(req) {
  const coreShell = base.add(RVA_G_CORE_SHELL).readPointer();
  if (coreShell.isNull()) {
    return { ok: false, dispatched_on_main_thread: true, uoper: 0, ret: 0, detail: 'g_pCoreShell is null' };
  }

  const kind = req.op;
  if (kind === 'repair_one') {
    const fail = (detail) => ({ok:false, dispatched_on_main_thread:true, uoper:0x26, detail});
    const index = req.n_idx | 0;
    const expectedId = req.dw_id >>> 0;
    const maximumQuote = req.maximum_quote | 0;
    const pool = coreShell.add(0x2736A0).readPointer();
    if (pool.isNull()) return fail('ItemPool is null');
    const cap = pool.add(4).readS32();
    if (cap <= 0 || cap > 512 || index < 1 || index >= cap || expectedId === 0 || maximumQuote < 0)
      return fail('Repair identity/capacity rejected');
    const table = pool.readPointer();
    if (table.isNull()) return fail('Item table is null');
    const item = table.add(index*4).readPointer();
    if (item.isNull() || item.add(4).readU32() !== expectedId) return fail('Repair item changed');
    const max = item.add(0xA4).readS32(), cur = item.add(0xB4).readS32();
    if (max <= 0 || cur < 0 || cur >= max || item.add(0xB8C).readU8() !== 0)
      return fail('Repair durability/genre rejected');
    const child = item.add(0xB18).readPointer();
    if (!child.isNull() && !child.add(4).readPointer().isNull()) return fail('Recursive repair quote is unverified');
    const detail = item.add(0xB8D).readU8();
    const price = item.add(0x4A4).readS32(), factor = item.add(0xC6).readS16();
    const checked = (value) => {
      if (value < -2147483648n || value > 2147483647n) throw new Error('Repair i32 overflow');
      return value;
    };
    let quote = 0n;
    if (detail !== 107 && detail !== 112) {
      const missing = checked(BigInt(max)-BigInt(cur));
      if ((detail>=108 && detail<=111) || (detail>=119 && detail<=121) || detail===190)
        quote = checked(100000n*missing);
      else {
        quote = checked(BigInt(price)*missing)/BigInt(max);
        if (factor>0) quote = checked(quote + checked(quote*BigInt(factor))/60n);
        if (quote<1n) quote=1n;
        if (cur===0) quote=checked(quote*2n);
      }
    }
    const players = coreShell.add(0x273680).readPointer();
    if (players.isNull() || players.add(4).readS32()<=1 || players.readPointer().isNull())
      return fail('Player root rejected');
    const player = players.readPointer().add(4).readPointer();
    if (player.isNull() || player.add(0x1F8).readS32()<Number(quote) || quote>BigInt(maximumQuote))
      return fail('Repair quote exceeds fresh cash or authorized quote');
    // Phase A op26 dispatch, confirmed at 0x00968CF4: {object_kind=5, item_index}.
    const object = Memory.alloc(8);
    object.writeS32(5);
    object.add(4).writeS32(index);
    const ret = opReq0CFn(coreShell, 0x26, object, 0);
    return {ok:true, dispatched_on_main_thread:true, uoper:0x26, ret,
      detail:'Repair one exact item dispatched; durability postcondition pending'};
  }
  if (kind === 'interact_npc') {
    const index = req.npc_index | 0;
    const id = req.npc_id >>> 0;
    const key = req.template_key >>> 0;
    const fail = (reason) => ({ok:false, dispatched_on_main_thread:true, uoper:4, detail:reason});
    const pool = coreShell.add(0x273684).readPointer();
    if (pool.isNull()) return fail('NpcPool is null');
    const cap = pool.add(4).readS32();
    if (cap <= 0 || cap > 4096 || index < 0 || index >= cap || id === 0) return fail('NPC index/capacity rejected');
    const table = pool.readPointer();
    if (table.isNull()) return fail('NPC table is null');
    const target = table.add(index*4).readPointer();
    if (target.isNull() || target.add(4).readU32() !== id || target.add(0xD4).readS32() !== 6
        || target.add(0x6E18).readU32() !== key) return fail('NPC identity changed');
    const playerPool = coreShell.add(0x273680).readPointer();
    if (playerPool.isNull() || playerPool.add(4).readS32() <= 1) return fail('PlayerPool rejected');
    const players = playerPool.readPointer();
    if (players.isNull()) return fail('Player table is null');
    const player = players.add(4).readPointer();
    if (player.isNull()) return fail('Player is null');
    const ownIndex = player.add(0x9C).readS32();
    if (ownIndex < 0 || ownIndex >= cap) return fail('Self index rejected');
    const self = table.add(ownIndex*4).readPointer();
    if (self.isNull() || self.add(0x0C).readU32() !== target.add(0x0C).readU32()
        || self.add(0x10).readS32() !== target.add(0x10).readS32()) return fail('NPC map/subworld mismatch');
    // Verified callsite 0x0088C830. Dispatch only; response must be checked by Rust.
    sendNpcCommandFn(self, 4, id, 0, 0, 0, 0, 0, 0);
    return {ok:true, dispatched_on_main_thread:true, uoper:4,
      detail:'KNpc::SendCommand command 4 exact dwID dispatched; server ACK unverified'};
  }
  if (kind === 'level_up') {
    silentLevelUpConfirmUntilMs = Date.now() + 2500;
    const ret = opReqFn(coreShell, 0x10, ptr(0), 0);
    // Also immediately check if KUiMsgSel opened synchronously inside opReqFn
    const instantConfirmed = trySilentConfirmLevelUpMsgSel(coreShell);
    return {
      ok: true,
      dispatched_on_main_thread: true,
      uoper: 0x10,
      ret,
      detail: 'OperationRequest(0x10, 0, 0) SILENT LEVEL_UP dispatched (instant_confirm=' + instantConfirmed + ')'
    };
  }

  if (kind === 'answer_msgsel') {
    const optIdx = req.option_index, expected = req.identity;
    const msgSel = base.add(RVA_KUI_MSGSEL_SELF).readPointer();
    if (msgSel.isNull() || !expected || !msgSel.equals(ptr(expected.self_va)))
      return {ok:false,detail:'MSGSEL_CONTEXT_MISSING'};
    const live = msgselIdentity(msgSel);
    if (!Number.isInteger(optIdx) || optIdx < 0 || optIdx >= live.option_hex.length
        || expected.page !== live.page || expected.uparam !== live.uparam
        || JSON.stringify(expected.option_hex) !== JSON.stringify(live.option_hex))
      return {ok:false,detail:'MSGSEL_CONTEXT_CHANGED: label/count/page refused'};
    const ret = opReq0CFn(coreShell, 0x15, ptr(live.uparam), optIdx);
    closeAnsweredMsgSel(msgSel, live);
    return {
      ok: true,
      dispatched_on_main_thread: true,
      uoper: 0x15,
      ret,
      detail: 'ANSWER_MSGSEL exact vector/page/labels dispatched; old page closed; RAM ACK required'
    };
  }

  if (kind === 'alloc_stat') {
    const deltas = req.deltas || [0, 0, 0, 0, 0];
    const buf = Memory.alloc(16);
    for (let i = 0; i < 5; i++) {
      const v = Math.max(0, Math.min(65535, (deltas[i] | 0)));
      buf.add(i * 2).writeU16(v);
    }
    const ret = opReqFn(coreShell, 0x11, buf, 0);
    return {
      ok: true,
      dispatched_on_main_thread: true,
      uoper: 0x11,
      ret,
      detail: 'OperationRequest(0x11, [' + deltas.slice(0, 5).join(',') + '], 0) ALLOCATE_STAT dispatched'
    };
  }

  if (kind === 'team_create') {
    const ret = teamOpFn(coreShell, 0x05, ptr(0), 0);
    return { ok: true, dispatched_on_main_thread: true, uoper: 0x05, ret, detail: 'TeamOperation(0x05, 0, 0) TEAM_CREATE dispatched' };
  }

  if (kind === 'team_leave') {
    const ret = teamOpFn(coreShell, 0x09, ptr(0), 0);
    return { ok: true, dispatched_on_main_thread: true, uoper: 0x09, ret, detail: 'TeamOperation(0x09, 0, 0) TEAM_LEAVE dispatched' };
  }

  if (kind === 'team_invite' || kind === 'team_apply') {
    const uoper = kind === 'team_invite' ? 0x07 : 0x04;
    const npcIndex = (req.npc_index !== undefined && req.npc_index !== null) ? (req.npc_index | 0) : -1;
    let dwId = (req.npc_id >>> 0);
    let rawBytes = null;
    if (npcIndex >= 0) {
      const liveNpc = readNpcRawNameAndId(coreShell, npcIndex);
      if (liveNpc) {
        if (!dwId) dwId = liveNpc.dwId;
        rawBytes = liveNpc.rawName;
      }
    }
    // KUiPlayerItem layout verified from 0x96be65 / 0x96bf36:
    //   +0x00: char Name[64]
    //   +0x40: uint32_t uId (dwNpcID)
    //   +0x44: int32_t  nIndex (NpcPool index)
    const item = Memory.alloc(0x80);
    writeCStringBytes(item, 64, req.name || '', rawBytes);
    item.add(0x40).writeU32(dwId);
    item.add(0x44).writeS32(npcIndex);
    const ret = teamOpFn(coreShell, uoper, item, 0);
    return {
      ok: true,
      dispatched_on_main_thread: true,
      uoper,
      ret,
      detail: 'TeamOperation(0x' + uoper.toString(16) + ', dwId=0x' + dwId.toString(16) + ', idx=' + npcIndex + ') dispatched'
    };
  }

  if (kind === 'friend_add') {
    const npcIndex = (req.npc_index !== undefined && req.npc_index !== null) ? (req.npc_index | 0) : -1;
    let rawBytes = null;
    if (npcIndex >= 0) {
      const liveNpc = readNpcRawNameAndId(coreShell, npcIndex);
      if (liveNpc) rawBytes = liveNpc.rawName;
    }
    const nameBuf = Memory.alloc(64);
    writeCStringBytes(nameBuf, 64, req.name || '', rawBytes);
    const ret = opReqFn(coreShell, 0x36, nameBuf, 0);
    return {
      ok: true,
      dispatched_on_main_thread: true,
      uoper: 0x36,
      ret,
      detail: 'OperationRequest(0x36, name=' + (req.name || '') + ', 0) FRIEND_ADD dispatched'
    };
  }

  if (kind === 'use_item') {
    const nIdx = (req.n_idx | 0);
    const ret = opReqFn(coreShell, 0x0A, ptr(0), nIdx);
    return {
      ok: true,
      dispatched_on_main_thread: true,
      uoper: 0x0A,
      ret,
      detail: 'OperationRequest(0x0A, 0, nIdx=' + nIdx + ') USE_ITEM dispatched'
    };
  }

  if (kind === 'set_shortcut_skill') {
    const skillId = (req.skill_id | 0) & 0xFFFF;
    const ret = opReqFn(coreShell, 0x27, ptr(skillId), 0);
    // op 0x27 configures the bar at +0x640C, not the active combat skill.
    // Pinned SkillOperation op7 derives the learned level and calls the
    // validated setter at 0x8D5170 (+0x4310/+0x431C).
    let activeVerified = true;
    if (req.is_right) {
      skillOpFn(coreShell, 0x07, skillId, 0);
      const player = coreShell.add(0x273680).readPointer().readPointer().add(4).readPointer();
      activeVerified = player.add(0x4310).readU32() === skillId
        && player.add(0x431C).readS32() > 0;
    }
    return {
      ok: activeVerified,
      dispatched_on_main_thread: true,
      uoper: 0x27,
      ret,
      detail: 'SET_SKILL_SHORTCUT skill=' + skillId + '; active right skill RAM verified=' + activeVerified
    };
  }

  if (kind === 'sort_bag') {
    const room = (req.room !== undefined ? req.room : 2) | 0;
    const ret = opReq0CFn(coreShell, 0xBE, ptr(0), room);
    return {
      ok: true,
      dispatched_on_main_thread: true,
      uoper: 0xBE,
      ret,
      detail: 'OperationRequest0C(0xBE, 0, room=' + room + ') SORT_BAG dispatched'
    };
  }

  if (kind === 'store_money') {
    const isDeposit = req.is_deposit ? 1 : 0;
    const amount = (req.amount | 0);
    const ret = opReq0CFn(coreShell, 0x11, ptr(isDeposit), amount);
    return {
      ok: true,
      dispatched_on_main_thread: true,
      uoper: 0x11,
      ret,
      detail: 'OperationRequest0C(0x11, deposit=' + isDeposit + ', amount=' + amount + ') STORE_MONEY dispatched'
    };
  }

  if (kind === 'interact_nearest') {
    return {ok:false, dispatched_on_main_thread:true,
      detail:'WORLD_NATIVE_ONLY: exact kind-6 NPC binding required'};
  }

  if (kind === 'sell_item') {
    const nIdx = (req.n_idx | 0);
    const cnt = Math.max(1, (req.count | 0) || 1);
    const ret = opReqFn(coreShell, 0x38, ptr(nIdx), cnt);
    return {
      ok: true,
      dispatched_on_main_thread: true,
      uoper: 0x38,
      ret,
      detail: 'OperationRequest(0x38, nIdx=' + nIdx + ', count=' + cnt + ') SELL_ITEM dispatched'
    };
  }

  if (kind === 'meditate') {
    const ret = opReqFn(coreShell, 0x06, ptr(3), 0);
    return {
      ok: true,
      dispatched_on_main_thread: true,
      uoper: 0x06,
      ret,
      detail: 'OperationRequest(0x06, 3, 0) MEDITATE dispatched'
    };
  }

  if (kind === 'toggle_horse') {
    // Verified BtnHorse click handler 0x00A4CB34..0x00A4CBCB: OperationRequest(0x06, 1, 0)
    const ret = opReqFn(coreShell, 0x06, ptr(1), 0);
    return {
      ok: true,
      dispatched_on_main_thread: true,
      uoper: 0x06,
      ret,
      detail: 'OperationRequest(0x06, 1, 0) TOGGLE_HORSE dispatched'
    };
  }

  if (kind === 'action_point') {
    const argHex = String(req.arg_hex || '').trim().toLowerCase();
    if (!argHex || argHex.length > 512 || (argHex.length % 2) !== 0 || !/^[0-9a-f]+$/.test(argHex)) {
      return {ok: false, dispatched_on_main_thread: true, detail: 'ACTION_POINT_INVALID_HEX'};
    }
    const argBytes = [];
    for (let i = 0; i < argHex.length; i += 2) {
      const b = parseInt(argHex.slice(i, i + 2), 16);
      // Reject NUL, single-quote, backslash, CR, LF to prevent script injection.
      if (b === 0x00 || b === 0x27 || b === 0x5c || b === 0x0a || b === 0x0d) {
        return {ok: false, dispatched_on_main_thread: true, detail: 'ACTION_POINT_UNSAFE_BYTE'};
      }
      argBytes.push(b);
    }
    const prefix = [0x41,0x63,0x74,0x69,0x6f,0x6e,0x50,0x6f,0x69,0x6e,0x74,0x28,0x27]; // ActionPoint('
    const suffix = [0x27,0x29,0x00]; // ')\0
    const full = prefix.concat(argBytes, suffix);
    const buf = Memory.alloc(full.length);
    for (let i = 0; i < full.length; i++) {
      buf.add(i).writeU8(full[i]);
    }
    lastAutoMoveKey = '';
    lastAutoMoveMap = 0;
    const ret = execClientScriptFn(buf);
    return {
      ok: true,
      dispatched_on_main_thread: true,
      uoper: 0x34,
      ret,
      detail: 'ExecuteClientScript(0x00C56CB0) ActionPoint dispatched (' + argBytes.length + ' bytes)'
    };
  }

  if (kind === 'pickup_obj') {
    opReqFn(coreShell, 0x35, ptr(0), 0); // Stop KAutoMove before picking up ground item
    const objId = (req.obj_id >>> 0);
    let objIndex = 0;
    const objSet = coreShell.add(0x2AD55C).readPointer();
    if (!objSet.isNull() && objId > 0) {
      const cap = objSet.add(0x54).readS32();
      const baseArr = objSet.add(0x5C).readPointer();
      if (!baseArr.isNull() && cap > 0) {
        for (let i = 1; i < Math.min(cap, 256); i++) {
          const o = baseArr.add(i * 0x1184);
          if ((o.readU32() >>> 0) === objId && o.add(0x18).readS32() >= 0) {
            objIndex = i;
            break;
          }
        }
      }
    }
    if (objIndex > 0) {
      const ret = opReq0CFn(coreShell, 0x08, ptr(0), objIndex);
      return {
        ok: true,
        dispatched_on_main_thread: true,
        uoper: 0x08,
        ret,
        detail: 'OperationRequest0C(0x08, 0, objIndex=' + objIndex + ', id=' + objId + ') PICKUP_OBJ dispatched'
      };
    }
    // A burst may outlive the first successful pickup. Never reuse the request's
    // old slot: the cleared row has dwID=-1 and coordinates (0,0), which arms a
    // persistent invalid object chase through KNpc AI at 0x008FD795..0x008FD96F.
    const ret = opReq0CFn(coreShell, 0x08, ptr(0), -1);
    return {
      ok: true,
      dispatched_on_main_thread: true,
      uoper: 0x08,
      ret,
      target_absent: true,
      detail: 'Exact object absent; native pickup context cleared (no nearest fallback)'
    };
  }

  if (kind === 'walk_to') {
    // Dispatch the exact endpoint checked against RAM terrain by Rust.
    const xMps = req.x_mps;
    const yMps = req.y_mps;
    const exactMps = req.coordinate_space === 'mps';
    if (!Number.isInteger(xMps) || !Number.isInteger(yMps)
        || xMps < -2147483648 || xMps > 2147483647
        || yMps < -2147483648 || yMps > 2147483647
        || (!exactMps && (xMps !== req.x_map * 256 || yMps !== req.y_map * 512))) {
      return {ok: false, detail: 'WALK_MPS_MISMATCH: missing or invalid checked terrain endpoint'};
    }
    // Recover stale pickup context from an earlier worker/burst before walking.
    // OperationRequest0C(8,0,-1) takes the <=0 branch at 0x00969D73 and clears
    // A90/A94. Do not mutate these fields directly or stop a living combat lock.
    const owner = coreShell.add(0x273680).readPointer().readPointer().add(4).readPointer();
    const ownNpc = selfNpcFromPool(coreShell,owner);
    const objectId = ownNpc.add(0xA90).readU32();
    const objectIndex = ownNpc.add(0xA94).readS32();
    if (objectId !== 0 && objectIndex > 0) {
      const objects = coreShell.add(0x2AD55C).readPointer();
      const cap = objects.isNull() ? 0 : objects.add(0x54).readS32();
      const arr = objects.isNull() ? ptr(0) : objects.add(0x5C).readPointer();
      const row = !arr.isNull() && objectIndex < cap ? arr.add(objectIndex*0x1184) : ptr(0);
      if (objectId === 0xFFFFFFFF || row.isNull() || row.readU32() !== objectId
          || row.add(0x18).readS32() < 0) {
        opReq0CFn(coreShell,0x08,ptr(0),-1);
      }
    }
    let curMap = 0, curX = 0, curY = 0;
    let p1Ptr = ptr(0);
    try {
      const npcList = coreShell.add(0x273680).readPointer();
      if (!npcList.isNull()) {
        const arr = npcList.readPointer();
        if (!arr.isNull()) {
          p1Ptr = arr.add(4).readPointer();
          if (!p1Ptr.isNull()) {
            const knpc = selfNpcFromPool(coreShell,p1Ptr);
            if (!knpc.isNull()) {
              curMap = knpc.add(0x0C).readS32();
              curX = (knpc.add(0x323C).readS32() / 256) | 0;
              curY = (knpc.add(0x3240).readS32() / 512) | 0;
            }
          }
        }
      }
    } catch (_e) {}
    if (curMap <= 0) return {ok:false,detail:'WALK_MAP_UNKNOWN'};
    if (req.pathfinder === true && (!Number.isInteger(req.expected_map_id)
        || req.expected_map_id !== curMap)) {
      return {ok:false,detail:'NAV_MAP_CHANGED: destination belongs to another map'};
    }
    const curMpsX = ownNpc.add(0x323C).readS32();
    const curMpsY = ownNpc.add(0x3240).readS32();
    const dx = xMps - curMpsX, dy = yMps - curMpsY;
    const alignedX = Math.floor(xMps/32)*32, alignedY = Math.floor(yMps/32)*32;
    const adx = alignedX - curMpsX, ady = alignedY - curMpsY;
    // Use PlayerBehave(0x34) only for longer legs (>= 128 MPS / 4 terrain cells
    // after 32-MPS floor-alignment). Shorter steps use exact OperationRequest(0x03)
    // so PlayerBehave(0x34) never spams "Đi: ... / Đến: ..." without moving.
    if (req.pathfinder === true || (dx*dx+dy*dy > 32*32 && adx*adx+ady*ady >= 128*128)) {
      const walkKey = curMap + ':' + alignedX + ',' + alignedY;
      const dPrevX = alignedX - lastAutoMoveX, dPrevY = alignedY - lastAutoMoveY;
      const nearActivePath = lastAutoMoveKey !== '' && curMap === lastAutoMoveMap
          && (walkKey === lastAutoMoveKey || (dPrevX*dPrevX + dPrevY*dPrevY <= 192*192));
      if (nearActivePath && ownNpc.add(0xC4).readS32() === 1
          && Date.now()-lastAutoMoveAt < 2500)
        return {ok:true,dispatched_on_main_thread:true,uoper:0x34,detail:'Engine path remains active'};
      const option = pathFinderGetOptionFn();
      const buf = Memory.alloc(16);
      buf.writeS32(curMap);
      buf.add(4).writeS32(alignedX);
      buf.add(8).writeS32(alignedY);
      buf.add(12).writeS32(option);
      opReqFn(coreShell, 0x13, ptr(0), 0);
      lastSelectedNpcIndex = 0;
      lastSelectedNpcId = 0;
      const retA = opReqFn(coreShell, 0x34, buf, 0);
      lastAutoMoveKey = walkKey;
      lastAutoMoveMap = curMap;
      lastAutoMoveX = alignedX;
      lastAutoMoveY = alignedY;
      lastAutoMoveAt = Date.now();
      return {
        ok: true,
        dispatched_on_main_thread: true,
        uoper: 0x34,
        ret: retA,
        detail: 'PlayerBehave 0x13 -> 0x34 map=' + curMap + ' x=' + alignedX
          + ' y=' + alignedY + ' path_option=' + option
      };
    }
    lastAutoMoveKey = '';
    lastAutoMoveMap = 0;
    const ret = opReqFn(coreShell, 0x03, ptr(xMps), yMps);
    return {
      ok: true,
      dispatched_on_main_thread: true,
      uoper: 0x03,
      ret,
      detail: 'OperationRequest(0x03, ' + xMps + ', ' + yMps + ') WALK_TO dispatched'
    };
  }

  if (kind === 'equip_item') {
    const nIdx = (req.n_idx | 0);
    const x = (req.x | 0);
    const y = (req.y | 0);
    const obj = Memory.alloc(0x28);
    obj.writeByteArray(new Uint8Array(0x28).buffer);
    obj.writeU32(5);          // CGOG_ITEM
    obj.add(0x04).writeS32(nIdx);
    obj.add(0x0C).writeS32(x);
    obj.add(0x10).writeS32(y);
    obj.add(0x14).writeS32(1);
    obj.add(0x18).writeS32(1);
    obj.add(0x1C).writeS32(5); // UOC_ITEM_TAKE_WITH
    const ret = opReq0CFn(coreShell, 0x16, obj, 5);
    return {
      ok: true,
      dispatched_on_main_thread: true,
      uoper: 0x16,
      ret,
      detail: 'OperationRequest0C(0x16, nIdx=' + nIdx + ', x=' + x + ', y=' + y + ') EQUIP_ITEM dispatched'
    };
  }

  if (kind === 'buy_item') {
    const shopIdx = (req.shop_n_idx | 0);
    const cnt = Math.max(1, (req.count | 0));
    const obj = Memory.alloc(0x28);
    obj.writeByteArray(new Uint8Array(0x28).buffer);
    obj.writeU32(11);          // CGOG_NPCSELLITEM (0x0B verified live on KUiShop Buy)
    obj.add(0x04).writeS32(shopIdx);
    obj.add(0x08).writeU32(0x3f800000);
    obj.add(0x14).writeS32(1);
    obj.add(0x18).writeS32(1);
    obj.add(0x1C).writeS32(0xB); // UOC_NPC_SHOP
    obj.add(0x20).writeS32(cnt);
    const ret = opReq0CFn(coreShell, 0x24, obj, 0);
    return {
      ok: true,
      dispatched_on_main_thread: true,
      uoper: 0x24,
      ret,
      detail: 'OperationRequest0C(0x24, shop_n_idx=' + shopIdx + ', count=' + cnt + ') BUY_ITEM dispatched'
    };
  }

  if (kind === 'bound_combat') {
    const index = req.npc_index | 0, id = req.npc_id >>> 0;
    const pool = coreShell.add(0x273684).readPointer();
    const cap = pool.isNull() ? 0 : pool.add(4).readS32();
    const table = pool.isNull() ? ptr(0) : pool.readPointer();
    if (index < 2 || index >= cap || cap > 4096 || table.isNull() || !id
        || !req.expected_name || !Number.isInteger(req.template_key))
      return {ok:false,detail:'COMBAT_TARGET_REJECTED: bound identity missing'};
    const target = table.add(index*4).readPointer();
    if (target.isNull() || target.add(4).readU32() !== id
        || target.add(0xD4).readS32() !== 0 || target.add(0x294).readS32() <= 0
        || target.add(0x6E18).readU32() !== (req.template_key >>> 0))
      return {ok:false,detail:'COMBAT_TARGET_REJECTED: dwID/kind/template changed'};
    const self = selfNpcFromPool(coreShell,
      coreShell.add(0x273680).readPointer().readPointer().add(4).readPointer());
    if (self.isNull() || self.add(0x0C).readU32() !== target.add(0x0C).readU32()
        || self.add(0x10).readS32() !== target.add(0x10).readS32())
      return {ok:false,detail:'COMBAT_TARGET_REJECTED: map/subworld changed'};
    if (lastSelectedNpcId !== id || lastSelectedNpcIndex !== index) {
      const result = executeOnMainThread({op:'select_npc',npc_id:id,npc_index:index});
      if (!result.ok || !req.cast) return result;
    }
    if (!req.cast) return {ok:true,dispatched_on_main_thread:true,uoper:0,
      detail:'Exact bound target already selected; target_locked_only'};
    return executeOnMainThread({op:'basic_attack',npc_index:index});
  }

  if (kind === 'select_npc') {
    const npcIndex = (req.npc_index | 0);
    const npcId = (req.npc_id >>> 0);
    const pool = coreShell.add(0x273684).readPointer();
    if (pool.isNull() || npcIndex < 2 || npcIndex >= pool.add(4).readS32()
        || pool.add(4).readS32() > 4096 || pool.readPointer().isNull())
      return {ok:false,detail:'COMBAT_TARGET_REJECTED: pool/index'};
    const target = pool.readPointer().add(npcIndex*4).readPointer();
    if (target.isNull() || target.add(4).readU32() !== npcId
        || target.add(0xD4).readS32() !== 0 || target.add(0x294).readS32() <= 0)
      return {ok:false,detail:'COMBAT_TARGET_REJECTED: live kind-0 identity required'};
    if (npcIndex > 0) {
      lastSelectedNpcIndex = npcIndex;
      lastSelectedNpcId = npcId;
    }
    // Binding is worker-local. op1F sends a vendor-view packet (0x42/dwID);
    // it is not a combat context setter and must never be used here.
    return {
      ok: true,
      dispatched_on_main_thread: true,
      uoper: 0,
      ret: 0,
      native_calls: [],
      detail: 'Exact kind-0 identity bound locally; target_locked_only'
    };
  }

  if (kind === 'basic_attack') {
    let targetIdx = (req.npc_index | 0) || lastSelectedNpcIndex;
    try {
      const nPool = coreShell.add(0x273684).readPointer();
      if (!nPool.isNull()) {
        const nArr = nPool.readPointer();
        const nMax = Math.min(nPool.add(4).readS32(), 4096);
        let aliveOk = false;
        if (targetIdx > 1 && targetIdx < nMax && !nArr.isNull()) {
          const npc = nArr.add(targetIdx * 4).readPointer();
          if (!npc.isNull()) {
            const hp = npc.add(0x294).readS32();
            const dwId = (npc.add(0x04).readU32() >>> 0);
            if (hp > 0 && npc.add(0xD4).readS32() === 0 && lastSelectedNpcId > 0 && dwId === lastSelectedNpcId) {
              aliveOk = true;
            }
          }
        }
        if (!aliveOk && lastSelectedNpcId > 0 && !nArr.isNull()) {
          targetIdx = 0;
          for (let i = 2; i < nMax; i++) {
            const npc = nArr.add(i * 4).readPointer();
            if (npc.isNull()) continue;
            if ((npc.add(0x04).readU32() >>> 0) === lastSelectedNpcId && npc.add(0x294).readS32() > 0
                && npc.add(0xD4).readS32() === 0) {
              targetIdx = i;
              lastSelectedNpcIndex = i;
              aliveOk = true;
              break;
            }
          }
        }
        if (!aliveOk) {
          targetIdx = 0;
        }
      }
    } catch (_e) {}
    if (targetIdx > 0) {
      // Selection interrupts prior navigation once. Repeated STOP commands
      // cancel the game's own approach on every burst step.
      const player = coreShell.add(0x273680).readPointer().readPointer().add(4).readPointer();
      const selfNpc = selfNpcFromPool(coreShell,player);
      if ((selfNpc.add(0x6F6C).readU32() & 8) !== 0) return {
        ok:false,dispatched_on_main_thread:true,combat_state:'movement_only',native_calls:[],
        detail:'COMBAT_MOVEMENT_ONLY: pinned right-target branch cannot arm here'};
      const skillId = player.add(0x4310).readU32();
      const skillLevel = player.add(0x431C).readS32();
      const manager = base.add(0x014C43A0 - 0x258C).readPointer();
      const skill = physicalSkill(manager, skillId);
      const doing = selfNpc.add(0xC4).readS32();
      const blocked = !skill || skill.style !== 0 || skill.object.isNull()
        || skillId !== player.add(0x430C).readU32() || skillLevel <= 0 || skillLevel > 99
        || (selfNpc.add(0x6F6C).readU32() & 0x2) !== 0 || doing === 5 || doing === 6
        || canNpcCommandFn(selfNpc,3) !== 1;
      if (blocked) return {ok:false, dispatched_on_main_thread:true, combat_state:'cast_blocked',
        detail:'COMBAT_CAST_BLOCKED: native command guard, skill, mount or doing rejected'};
      const targetNpc = coreShell.add(0x273684).readPointer().readPointer().add(targetIdx*4).readPointer();
      const radius = skill.object.add(skillLevel*0x170 + 0x98).readS32();
      const dx = targetNpc.add(0x323C).readS32() - selfNpc.add(0x323C).readS32();
      const dy = targetNpc.add(0x3240).readS32() - selfNpc.add(0x3240).readS32();
      if (radius <= 0 || dx*dx + dy*dy > radius*radius) return {
        ok:false, dispatched_on_main_thread:true, combat_state:'out_of_range',
        detail:'COMBAT_OUT_OF_RANGE: exact MPS radius requires terrain approach'};
      const bindingMatches = player.add(0xCBA4).readS32() === targetIdx
        && player.add(0xCBA8).readU32() === lastSelectedNpcId
        && selfNpc.add(0xA88).readU32() === lastSelectedNpcId
        && selfNpc.add(0xA8C).readS32() === targetIdx
        && selfNpc.add(0x6E20).readU16() === skillId;
      // An animation from the previous target is not an ACK for this binding.
      if (bindingMatches && (doing === 7 || doing === 8
          || (lastCombatCastTarget === lastSelectedNpcId
              && Date.now() - lastCombatCastAt < 800))) {
        return {ok:true, dispatched_on_main_thread:true, uoper:0x02, combat_state:
          doing === 7 || doing === 8 ? 'attack_in_progress' : 'target_locked_only',
          detail:'Waiting for cast/HP observation; no repeated native input'};
      }
      const nativeCalls = [];
      // Pinned dispatcher 0x95AA4F: mode 1 returns after context selection.
      // Mode 2 also calls KPlayer target setter 0x8D4610 (+0xCBA4/+0xCBA8),
      // arming the game's normal automatic attack rather than just selecting.
      if (!bindingMatches) {
        skillOpFn(coreShell, 0x02, targetIdx, 2);
        nativeCalls.push({rva:'0x0095A1B0',args:[2,targetIdx,2]});
      }
      if (player.add(0xCBA4).readS32() !== targetIdx
          || player.add(0xCBA8).readU32() !== lastSelectedNpcId
          || selfNpc.add(0xA88).readU32() !== lastSelectedNpcId
          || selfNpc.add(0xA8C).readS32() !== targetIdx
          || selfNpc.add(0x6E20).readU16() !== skillId) return {
        ok:false,dispatched_on_main_thread:true,combat_state:'arm_unconfirmed',native_calls:nativeCalls,
        detail:'COMBAT_ARM_UNCONFIRMED: mode-2 RAM postcondition missing'};
      // Pinned standard cast branch at 0x95B811..0x95B83D, SysV stack arguments.
      // Mode 2 above binds only; SendCommand runs the game's own command guards.
      const mpBefore = selfNpc.add(0x2C8).readS32();
      sendNpcCommandFn(selfNpc, 3, 0xFFFFFFFF, lastSelectedNpcId,
        (skillLevel << 16) | skillId, 0, 0, 0, 0);
      nativeCalls.push({rva:'0x00948F20',args:[3,-1,lastSelectedNpcId,
        (skillLevel << 16) | skillId,0,0,0,0]});
      lastCombatCastAt = Date.now();
      lastCombatCastTarget = lastSelectedNpcId;
      const afterDoing = selfNpc.add(0xC4).readS32();
      const progressing = afterDoing === 7 || afterDoing === 8 || selfNpc.add(0x2C8).readS32() < mpBefore;
      return {
        ok: true,
        dispatched_on_main_thread: true,
        uoper: 0x02,
        ret: 0,
        combat_state: progressing ? 'attack_in_progress' : 'target_locked_only',
        damage_verified: false,
        native_calls: nativeCalls,
        detail: 'Native guarded cast submitted; damage postcondition pending'
      };
    }
    // A dead/recycled target ends the burst without clearing context or entering
    // the unrelated equipment branch of OperationRequest(0x07).
    return {
        ok: true,
        dispatched_on_main_thread: true,
        uoper: 0x02,
        ret: 0,
        target_dead: true,
        detail: 'Target no longer alive; burst ended without further native input'
      };
  }

  if (kind === 'set_pk_mode') {
    const mode = (req.mode | 0);
    const pPool = coreShell.add(0x273680).readPointer();
    if (pPool.isNull()) {
      return { ok: false, dispatched_on_main_thread: true, uoper: 0x26, ret: 0, detail: 'PlayerPool null' };
    }
    const pArr = pPool.readPointer();
    const player = pArr.isNull() ? ptr(0) : pArr.add(4).readPointer();
    if (player.isNull()) {
      return { ok: false, dispatched_on_main_thread: true, uoper: 0x26, ret: 0, detail: 'KPlayer[1] null' };
    }
    setPkStateFn(player.add(0x3774), mode, 0);
    return {
      ok: true,
      dispatched_on_main_thread: true,
      uoper: 0x26,
      ret: 1,
      detail: 'KPlayerPK::ApplySetNormalPKState(KPlayer+0x3774, mode=' + mode + ', 0) SET_PK_MODE dispatched'
    };
  }

  return { ok: false, dispatched_on_main_thread: true, uoper: 0, ret: 0, detail: 'Unsupported op: ' + kind };
}

Interceptor.attach(breatheAddr, {
  onEnter: function () {
    breatheTicks++;
    lastMainThreadId = Process.getCurrentThreadId();
    if (silentLevelUpConfirmUntilMs > 0) {
      const coreShell = base.add(RVA_G_CORE_SHELL).readPointer();
      if (!coreShell.isNull()) {
        trySilentConfirmLevelUpMsgSel(coreShell);
      }
    }
    if (pendingQueue.length > 0) {
      const job = pendingQueue[0];
      const nowMs = Date.now();
      if (job.nextDueMs !== undefined && nowMs < job.nextDueMs) return;
      try {
        const isBurst = job.req.op === 'attack_burst' || job.req.op === 'pickup_burst';
        const res = executeOnMainThread(isBurst ? burstStepRequest(job.req) : job.req);
        res.main_thread_id = lastMainThreadId;
        res.breathe_ticks = breatheTicks;
        if (!isBurst || !res.ok) {
          pendingQueue.shift();
          job.done(res);
          return;
        }
        job.completed = (job.completed || 0) + 1;
        if (job.completed >= job.repeats || (job.req.op === 'attack_burst' && res.target_dead)) {
          pendingQueue.shift();
          res.detail = job.req.op + ' completed ' + job.completed + ' steps: ' + res.detail;
          job.done(res);
        } else {
          job.nextDueMs = nowMs + job.intervalMs;
        }
      } catch (e) {
        pendingQueue.shift();
        job.done({
          ok: false,
          dispatched_on_main_thread: true,
          uoper: 0,
          ret: 0,
          detail: 'Exception on main thread: ' + String(e)
        });
      }
    }
  }
});

rpc.exports = {
  ping: function () {
    const coreShell = base.add(RVA_G_CORE_SHELL).readPointer();
    return {
      ok: true,
      lib_base: base.toString(),
      core_shell: coreShell.toString(),
      breathe_ticks: breatheTicks,
      main_thread_id: lastMainThreadId
    };
  },
  dispatch: function (req) {
    return new Promise(function (resolve) {
      if (req.op === 'attack_burst' || req.op === 'pickup_burst') {
        const burst = normalizeBurst(req);
        pendingQueue.push({
          req,
          done: resolve,
          repeats: burst.repeats,
          intervalMs: burst.intervalMs,
          completed: 0,
          nextDueMs: 0
        });
      } else {
        pendingQueue.push({ req, done: resolve });
      }
    });
  },
  scanPlayers: function () {
    const coreShell = base.add(RVA_G_CORE_SHELL).readPointer();
    if (coreShell.isNull()) return [];
    const pPool = coreShell.add(0x273680).readPointer();
    const selfPlayer = pPool.readPointer().add(4).readPointer();
    const selfNpc = selfNpcFromPool(coreShell,selfPlayer);
    const selfId = selfNpc.add(4).readU32();
    const selfMap = selfNpc.add(0x0C).readU32();
    const selfX = (selfNpc.add(0x323C).readS32() / 256) | 0;
    const selfY = (selfNpc.add(0x3240).readS32() / 512) | 0;

    const nPool = coreShell.add(0x273684).readPointer();
    const nTbl = nPool.readPointer();
    const cap = Math.min(nPool.add(4).readS32(), 256);
    const out = [];
    for (let i = 0; i < cap; i++) {
      const p = nTbl.add(i * 4).readPointer();
      if (p.isNull()) continue;
      const kind = p.add(0xD4).readS32();
      if (kind !== 5) continue;
      const dwId = p.add(4).readU32();
      const mapId = p.add(0x0C).readU32();
      const lv = p.add(0x72).readS16();
      const state = p.add(0x6F6C).readU32();
      const px = (p.add(0x323C).readS32() / 256) | 0;
      const py = (p.add(0x3240).readS32() / 512) | 0;
      const rawBytes = new Uint8Array(p.add(0x44).readByteArray(64));
      let end = rawBytes.indexOf(0);
      if (end < 0) end = 64;
      let hex = '';
      let ascii = '';
      for (let k = 0; k < end; k++) {
        hex += rawBytes[k].toString(16).padStart(2, '0');
        ascii += (rawBytes[k] >= 32 && rawBytes[k] < 127) ? String.fromCharCode(rawBytes[k]) : '?';
      }
      if (end === 0) continue;
      out.push({
        npc_index: i,
        npc_id: dwId,
        is_self: dwId === selfId,
        map_id: mapId,
        level: lv,
        pos_x: px,
        pos_y: py,
        in_team: (state & 0x2000) !== 0,
        refuse_team: (state & 0x20) !== 0,
        name_ascii: ascii,
        name_hex: hex,
        dist: Math.hypot(px - selfX, py - selfY)
      });
    }
    out.sort((a, b) => a.dist - b.dist);
    return { self_id: selfId, self_map: selfMap, self_x: selfX, self_y: selfY, players: out };
  }
};
"""


def run_adb(serial: str, *args: str, timeout: int = 8) -> str:
    res = subprocess.run(
        ["adb", "-s", serial, *args],
        capture_output=True,
        text=True,
        timeout=timeout,
        creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
    )
    return (res.stdout or "").strip()


def ensure_frida_server(serial: str, local_port: int) -> None:
    ps = run_adb(serial, "shell", "su -c 'pidof frida-server'")
    if not ps:
        # Start frida-server detached in background (already installed at /data/local/tmp/frida-server)
        subprocess.Popen(
            ["adb", "-s", serial, "shell", "su -c 'nohup /data/local/tmp/frida-server -l 127.0.0.1:27042 >/dev/null 2>&1 &'"],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
        )
        for _ in range(15):
            time.sleep(0.4)
            if run_adb(serial, "shell", "su -c 'pidof frida-server'"):
                break
    run_adb(serial, "forward", f"tcp:{local_port}", "tcp:27042")


class NativeBridgeSession:
    def __init__(self, serial: str, local_port: int = DEFAULT_FRIDA_PORT) -> None:
        self.serial = serial
        self.local_port = local_port
        self.pid: int | None = None
        self.session: Any = None
        self.script: Any = None

    def ensure_attached(self) -> None:
        import frida

        pid_str = run_adb(self.serial, "shell", f"pidof {PKG}")
        if not pid_str:
            raise RuntimeError(f"Game process {PKG} is not running on {self.serial}")
        cur_pid = int(pid_str.split()[0])
        if self.session is not None and self.script is not None and self.pid == cur_pid:
            try:
                self.script.exports_sync.ping()
                return
            except Exception:
                self.close()

        ensure_frida_server(self.serial, self.local_port)
        dm = frida.get_device_manager()
        dev = dm.add_remote_device(f"127.0.0.1:{self.local_port}")
        self.session = dev.attach(cur_pid)
        self.script = self.session.create_script(FRIDA_AGENT_JS)
        self.script.load()
        self.pid = cur_pid
        # Wait briefly for at least 1 Breathe tick to verify main-thread hook is alive
        for _ in range(20):
            info = self.script.exports_sync.ping()
            if info.get("breathe_ticks", 0) > 0:
                break
            time.sleep(0.05)

    def dispatch(self, req: dict[str, Any]) -> dict[str, Any]:
        self.ensure_attached()
        if req.get("op") == "ping":
            return self.script.exports_sync.ping()
        if req.get("op") == "scan_players":
            return self.script.exports_sync.scan_players()
        result = self.script.exports_sync.dispatch(req)
        if req.get("op") in ("bound_combat", "select_npc", "basic_attack", "pickup_obj", "pickup_burst", "team_invite",
                             "team_apply", "interact_npc", "walk_to", "answer_msgsel"):
            # Per-device bounded native receipts contain identities, never names or credentials.
            directory = Path(__file__).resolve().parent.parent / "logs/native"
            directory.mkdir(parents=True, exist_ok=True)
            serial = "".join(c for c in self.serial if c.isalnum() or c in "-_")
            path = directory / f"{serial}-{self.pid}.jsonl"
            if path.exists() and path.stat().st_size >= 5_000_000:
                path.replace(path.with_suffix(".jsonl.1"))
            record = {"at_ms": int(time.time()*1000), "pid": self.pid,
                      "op": req.get("op"), "npc_id": req.get("npc_id"),
                      "npc_index": req.get("npc_index"), "receipt": result}
            with path.open("a", encoding="utf-8") as trace:
                trace.write(json.dumps(record, ensure_ascii=False)+"\n")
        return result

    def close(self) -> None:
        try:
            if self.script is not None:
                self.script.unload()
        except Exception:
            pass
        try:
            if self.session is not None:
                self.session.detach()
        except Exception:
            pass
        self.script = None
        self.session = None
        self.pid = None


def main() -> int:
    ap = argparse.ArgumentParser(description="ATFarm KHT2M Thread-Safe Native Bridge")
    ap.add_argument("--serial", default="emulator-5556")
    ap.add_argument("--port", type=int, default=DEFAULT_FRIDA_PORT)
    ap.add_argument("--serve", action="store_true", help="Run newline-delimited JSON-RPC loop on stdin/stdout")
    ap.add_argument("--op", choices=["ping", "level_up", "alloc_stat", "team_create", "team_leave", "team_invite", "team_apply", "friend_add", "scan_players"])
    ap.add_argument("--deltas", default="0,0,0,0,0", help="5 comma-separated u16 stat deltas [str,agi,eng,vit,dex]")
    ap.add_argument("--npc-id", type=int, default=0)
    ap.add_argument("--npc-index", type=int, default=-1)
    ap.add_argument("--name", default="")
    args = ap.parse_args()

    bridge = NativeBridgeSession(args.serial, args.port)

    if args.serve:
        for line in sys.stdin:
            line = line.strip()
            if not line:
                continue
            try:
                req = json.loads(line)
                out = bridge.dispatch(req)
            except Exception as e:
                out = {"ok": False, "dispatched_on_main_thread": False, "uoper": 0, "detail": str(e)}
            sys.stdout.write(json.dumps(out, ensure_ascii=False) + "\n")
            sys.stdout.flush()
        bridge.close()
        return 0

    if not args.op:
        ap.error("Specify --op or --serve")

    req: dict[str, Any] = {"op": args.op}
    if args.op == "alloc_stat":
        req["deltas"] = [int(x.strip()) for x in args.deltas.split(",")][:5]
    elif args.op in ("team_invite", "team_apply", "friend_add"):
        req["npc_id"] = args.npc_id
        req["npc_index"] = args.npc_index
        req["name"] = args.name

    try:
        res = bridge.dispatch(req)
        print(json.dumps(res, ensure_ascii=False))
        return 0 if res.get("ok", True) is not False else 1
    finally:
        bridge.close()


if __name__ == "__main__":
    raise SystemExit(main())
