const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");

// Exercise the shipped worker function with an isolated native-memory fixture.
const source = fs.readFileSync(path.join(__dirname, "../tools/kht2_native_bridge.py"), "utf8");
const start = source.indexOf("function executeOnMainThread(req) {");
const end = source.indexOf("\nInterceptor.attach(breatheAddr,", start);
assert(start > 0 && end > start);
const words = new Map();
class Pointer {
  constructor(address) { this.address = address; }
  add(n) { return new Pointer(this.address + n); }
  readPointer() { return new Pointer(this.readU32()); }
  readU32() { assert(words.has(this.address), `unmapped address ${this.address.toString(16)}`); return words.get(this.address) >>> 0; }
  readS32() { return this.readU32() | 0; }
  readU16() { return this.readU32() & 65535; }
  readU8() { return this.readU32() & 255; }
  readByteArray(size) { return Uint8Array.from({length:size},(_,i)=>this.add(i).readU8()).buffer; }
  writeS32(value) { this.writeU32(value); }
  writeU8(value) { words.set(this.address, value & 255); }
  equals(other) { return this.address === other.address; }
  writeU32(value) { words.set(this.address, value >>> 0); }
  isNull() { return this.address === 0; }
}
const base = new Pointer(0x10000000);
const core = 0x400000, pool = 0x500000, table = 0x600000, npc = 0x700000;
const players = 0x800000, playerTable = 0x810000, player = 0x820000, self = 0x830000;
[
  [base.address + 0x100, core], [core + 0x273684, pool],
  [pool, table], [pool + 4, 16], [table + 3 * 4, npc],
  [npc + 4, 15908], [npc + 0x294, 100], [npc + 0xD4, 0],
  [core + 0x273680, players], [players, playerTable],
  [playerTable + 4, player], [player + 0xA0, self],
  [player+0x9C,1], [table+4,self],
  [self + 0xA88, 15908], [self + 0xA8C, 3], [self+0x6E20,8],
  [player+0x4310,8], [player+0x431C,1], [player+0x430C,8],
  [player+0xCBA4,3], [player+0xCBA8,15908], [self+0xC4,0], [self+0x6F6C,0],
  [self+0x323C,43941], [self+0x3240,98825], [npc+0x323C,44000], [npc+0x3240,98825],
  [self+0x2C8,91], [base.address+0x014C43A0-0x258C,0x900000],
  [0x900000+0x28C,0x910000], [0x910000+0x10,8], [0x910000+0x14,8],
  [0x900000+0x58,0x920000], [0x900000+0x5C,0x930000],
  [0x920000+8*68+36,0], [0x930000+8*4,0x940000], [0x940000+0x170+0x98,96],
].forEach(([address, value]) => words.set(address, value));
const calls = [];
let allocated=0xE00000;
const context = {
  base, RVA_G_CORE_SHELL: 0x100,
  lastCombatCastAt:0,lastCombatCastTarget:0,
  canNpcCommandFn: () => 1,
  sendNpcCommandFn: (_,cmd,param,target,skill) => {calls.push(["cast",cmd,param,target,skill]);},
  ptr: n => new Pointer(n), lastSelectedNpcIndex: 3, lastSelectedNpcId: 15908,
  Memory:{alloc: size=>{const p=new Pointer(allocated); allocated+=size; return p;}},
  lastAutoMoveKey:"",lastAutoMoveMap:0,lastAutoMoveX:0,lastAutoMoveY:0,lastAutoMoveAt:0,
  pathFinderGetOptionFn:()=>{calls.push(["option"]);return 7;},
  opReqFn: (_, op, param) => { calls.push(["op", op, param ? param.address : 0]); return 1; },
  execClientScriptFn: (buf) => {
    const bytes = [];
    for (let i = 0; i < 128; i++) {
      const b = buf.add(i).readU8();
      if (b === 0) break;
      bytes.push(b);
    }
    calls.push(["script", bytes]);
    return 1;
  },
  skillOpFn: (_, op, index, mode) => {
    calls.push(["skill", op, index, mode]);
    if(op===2 && mode===2) {
      words.set(player+0xCBA4,index);words.set(player+0xCBA8,15908);
      words.set(self+0xA88,15908);words.set(self+0xA8C,index);words.set(self+0x6E20,8);
    }
    if (op === 7 && index === 147) {
      words.set(player + 0x4310, index);
      words.set(player + 0x431C, 1);
    }
    return 1;
  },
};
vm.createContext(context);
const helperStart = source.indexOf("function physicalSkill(");
vm.runInContext(source.slice(helperStart,source.indexOf("\nfunction matchesLevelUp",helperStart)),context);
vm.runInContext(source.slice(start, end), context);
const boundCombat = {op:"bound_combat",npc_id:15908,npc_index:3,
  template_key:123,expected_name:"fixture",cast:true};
words.set(npc+0x6E18,123);
words.set(self+0x0C,202);words.set(npc+0x0C,203);
words.set(self+0x10,0);words.set(npc+0x10,0);
assert.match(context.executeOnMainThread(boundCombat).detail,/map\/subworld changed/);
assert.equal(calls.length,0,"Map mismatch must issue zero native calls");
words.set(npc+0x0C,202);words.set(npc+0x10,1);
assert.match(context.executeOnMainThread(boundCombat).detail,/map\/subworld changed/);
assert.equal(calls.length,0,"Subworld mismatch must issue zero native calls");
words.set(npc+0x10,0);
for (let i = 0; i < 6; i++) {
  const receipt = context.executeOnMainThread({op: "basic_attack"});
  assert.equal(receipt.ok, true);
  assert.equal(receipt.uoper, 0x02);
}
assert.equal(calls.filter(([kind]) => kind === "cast").length, 1,
  "Repeated bursts must not cancel/reset the same cast");
assert(calls.filter(([kind, op]) => kind === "skill" && op === 2).every(call => call[3] === 2),
  "Pinned SkillOperation mode 2 arms the KPlayer auto-attack target; mode 1 only selects context");
assert.equal(calls.filter(([kind]) => kind === "op").length, 0,
  "An already selected target must approach without repeated STOP or SELECT");
words.set(self + 0xA88, 0);
context.lastCombatCastAt=0;
context.executeOnMainThread({op: "basic_attack"});
assert.deepEqual(calls.at(-2), ["skill",2,3,2], "A lost context is armed by SkillOperation");
assert.equal(calls.some(([kind, op]) => kind === "op" && op === 0x1F), false);
assert.deepEqual(calls.at(-1), ["cast",3,0xFFFFFFFF,15908,65544]);
assert.equal(calls.some(([kind, op]) => kind === "op" && op === 0x35), false);
// U225: doing belongs to the NPC, not to the requested target. An old
// animation or recent cast cannot acknowledge a different/lost binding.
for (const doing of [7, 8, 0]) {
  for (const [address, stale] of [
    [player+0xCBA4,4], [player+0xCBA8,15909],
    [self+0xA88,15909], [self+0xA8C,4], [self+0x6E20,9],
  ]) {
    words.set(self+0xC4,doing);
    words.set(address,stale);
    context.lastCombatCastTarget=15908;
    context.lastCombatCastAt=Date.now();
    const before=calls.length;
    assert.equal(context.executeOnMainThread(boundCombat).ok,true);
    assert.deepEqual(calls.slice(before),[
      ["skill",2,3,2], ["cast",3,0xFFFFFFFF,15908,65544],
    ],"Stale binding must be rearmed despite the previous animation/cooldown");
    const after=calls.length;
    assert.equal(context.executeOnMainThread(boundCombat).ok,true);
    assert.equal(calls.length,after,"An exact active/recent cast must remain deduplicated");
  }
}
// A mode-2 call whose index postcondition failed must never cast.
const validSkillOp=context.skillOpFn;
words.set(player+0xCBA4,4);
context.skillOpFn=()=>{};
const beforeUnconfirmed=calls.length;
assert.equal(context.executeOnMainThread(boundCombat).combat_state,"arm_unconfirmed");
assert.equal(calls.length,beforeUnconfirmed);
context.skillOpFn=validSkillOp;
words.set(player+0xCBA4,3);
words.set(self+0xC4,0);
words.set(npc+0x323C,44941);
const beforeRange = calls.length;
assert.equal(context.executeOnMainThread({op:"basic_attack"}).combat_state,"out_of_range");
assert.equal(calls.length,beforeRange);
words.set(npc+0x323C,44000);
words.set(0x920000+8*68+36,3);
assert.equal(context.executeOnMainThread({op:"basic_attack"}).combat_state,"cast_blocked");
words.set(0x920000+8*68+36,0);
const configured = context.executeOnMainThread({op: "set_shortcut_skill", skill_id: 147, is_right: true});
assert.equal(configured.ok, true);
assert.equal(words.get(player + 0x4310), 147);
const invalid = context.executeOnMainThread({op: "set_shortcut_skill", skill_id: 999, is_right: true});
assert.equal(invalid.ok, false, "A shortcut-only update cannot establish an active skill");
// The first burst step removes the object. Later steps must not arm a reused
// slot's dwID=-1 and send the player toward the cleared row at MPS (0,0).
const objSet=0xA00000, objRows=0xA10000, object=objRows+10*0x1184;
[[core+0x2AD55C,objSet],[objSet+0x54,12],[objSet+0x5C,objRows],
 [self+0xA90,0],[self+0xA94,0],[self+0x0C,407]]
 .forEach(([address,value])=>words.set(address,value));
for(let i=1;i<12;i++) {words.set(objRows+i*0x1184,0xFFFFFFFF);words.set(objRows+i*0x1184+0x18,0xFFFFFFFF);}
words.set(object,733);words.set(object+0x18,1);
context.opReq0CFn=(_,op,zero,index)=>{
  calls.push(["pickup",op,index]);
  words.set(self+0xA90,index>0 ? words.get(objRows+index*0x1184) : 0);
  words.set(self+0xA94,index>0 ? index : 0);
  if(index>0) {words.set(object,0xFFFFFFFF);words.set(object+0x18,0xFFFFFFFF);}
  return 1;
};
context.executeOnMainThread({op:"pickup_obj",obj_id:733,obj_index:10});
for(let n=0;n<2;n++) {
  assert.equal(context.executeOnMainThread({op:"pickup_obj",obj_id:733,obj_index:10}).target_absent,true);
}
assert.deepEqual(calls.filter(c=>c[0]==="pickup"),[["pickup",8,10],["pickup",8,-1],["pickup",8,-1]]);
assert.equal(words.get(self+0xA90),0);
assert.equal(calls.some(([kind,op])=>kind==="op" && op===0x4A),false);
words.set(self+0xA90,0xFFFFFFFF);words.set(self+0xA94,10);
context.lastAutoMoveKey="";
context.executeOnMainThread({op:"walk_to",coordinate_space:"mps",x_mps:43950,y_mps:98825});
assert.equal(words.get(self+0xA90),0,"Walk must recover stale pickup context");
words.set(npc + 0x294, 0);
const beforeDead = calls.length;
const dead = context.executeOnMainThread({op: "basic_attack"});
assert.equal(dead.target_dead, true);
assert.equal(calls.length, beforeDead, "Dead targets never invoke the legacy equipment fallback");
// B9: the pinned right-target mode-2 branch moves only when bit8 is set.
words.set(npc+0x294,100);
words.set(player+0x4310,8);
words.set(player+0xA0,0xdead0000); // stale alias must never be dereferenced
words.set(self+0x6F6C,0x3082908);
context.lastCombatCastAt=0;
const permitted=context.executeOnMainThread({op:"basic_attack"});
assert.equal(permitted.combat_state,'movement_only');
words.set(self+0x6F6C,0);
context.canNpcCommandFn=()=>0;
assert.equal(context.executeOnMainThread({op:"basic_attack"}).combat_state,"cast_blocked");
context.canNpcCommandFn=()=>1;
words.set(self+0x6F6C,2);
assert.equal(context.executeOnMainThread({op:"basic_attack"}).combat_state,"cast_blocked");
words.set(self+0x6F6C,0);
words.set(self+0xC4,5);
assert.equal(context.executeOnMainThread({op:"basic_attack"}).combat_state,"cast_blocked");
words.set(self+0xC4,0);
const beforePlayer=calls.length;
words.set(npc+0xD4,5);
assert.equal(context.executeOnMainThread({op:'select_npc',npc_id:15908,npc_index:3}).ok,false);
assert.equal(calls.length,beforePlayer);
words.set(npc+0xD4,0);
assert.equal(context.executeOnMainThread({op:'select_npc',npc_id:15908,npc_index:3}).ok,true);
assert.equal(calls.length,beforePlayer,"Binding kind0 never sends vendor packet 0x42");
console.log("PASS: native order/args, movement-only/range guard, kind5 refusal, zero vendor requests.");
// B10: engine calls consume a live, nonzero option, quantize both axes, and avoid restart storms.
context.opReqFn=(_,op,arg,mode)=>{
  calls.push(op===0x34 ? ["engine",op,arg.readS32(),arg.add(4).readS32(),
    arg.add(8).readS32(),arg.add(12).readS32(),mode] : ["engine",op,arg.address,mode]);
  return 1;
};
context.lastAutoMoveKey="";
context.executeOnMainThread({op:"walk_to",coordinate_space:"mps",x_mps:44203,y_mps:98917});
assert.deepEqual(calls.slice(-3),[["option"],["engine",0x13,0,0],
  ["engine",0x34,407,44192,98912,7,0]]);
words.set(self+0xC4,1);
const movingCalls=calls.length;
context.executeOnMainThread({op:"walk_to",coordinate_space:"mps",x_mps:44203,y_mps:98917});
assert.equal(calls.length,movingCalls,"Active engine path must not be reset every tick");
// Slightly shifted target within <=192 MPS while already moving must also deduplicate without 0x13/0x34 spam.
context.executeOnMainThread({op:"walk_to",coordinate_space:"mps",x_mps:44235,y_mps:98949});
assert.equal(calls.length,movingCalls,"Shifted active path within 192 MPS must not restart 0x13->0x34");
words.set(self+0xC4,0);
// B10: a different page, reordered labels or index overflow cannot select anything.
const wrongMapCalls=calls.length;
assert.equal(context.executeOnMainThread({op:"walk_to",coordinate_space:"mps",
  pathfinder:true,expected_map_id:999,x_mps:44203,y_mps:98917}).ok,false);
assert.equal(calls.length,wrongMapCalls);
context.lastAutoMoveKey="";
const delegated=context.executeOnMainThread({op:"walk_to",coordinate_space:"mps",
  pathfinder:true,expected_map_id:407,x_mps:60000,y_mps:100000});
assert.equal(delegated.uoper,0x34);
assert.deepEqual(calls.slice(-3),[["option"],["engine",0x13,0,0],
  ["engine",0x34,407,60000,100000,7,0]]);
const msg=0xF00000, strings=0xF10000;
context.RVA_KUI_MSGSEL_SELF=0x200;
words.set(base.address+0x200,msg);
[[4,0x80000000],[0x33F8,strings],[0x33FC,strings+36],[0x3400,strings+36],
 [0x3444,0],[0x33D0,123]].forEach(([off,v])=>words.set(msg+off,v));
["Yes","Teleport","No"].forEach((text,i)=>{
  const row=strings+i*12;words.set(row,text.length*2);
  [...Buffer.from(text)].forEach((b,j)=>words.set(row+1+j,b));
});
const identity={self_va:msg,page:0,uparam:123,option_hex:["596573","54656c65706f7274","4e6f"]};
const answers=[];
let closedMsgSel=0;
context.closeMsgSelFn=destroy=>{
  assert.equal(destroy,0,"The reusable MsgSel singleton must never be destroyed");
  closedMsgSel++;
  words.set(msg+4,0);
};
context.opReq0CFn=(_,op,param,index)=>{answers.push([op,param.address,index]);return 1;};
assert.equal(context.executeOnMainThread({op:"answer_msgsel",option_index:1,identity}).ok,true);
assert.deepEqual(answers,[[0x15,123,1]]);
assert.equal(closedMsgSel,1,"A successful answer must run the native window lifecycle");
assert.equal(words.get(msg+4),0);
words.set(msg+4,0x80000000);
words.set(msg+0x3444,1);
assert.equal(context.executeOnMainThread({op:"answer_msgsel",option_index:1,identity}).ok,false);
words.set(msg+0x3444,0);words.set(strings+13,"X".charCodeAt(0));
assert.equal(context.executeOnMainThread({op:"answer_msgsel",option_index:1,identity}).ok,false);
assert.equal(context.executeOnMainThread({op:"answer_msgsel",option_index:3,identity}).ok,false);
assert.equal(answers.length,1,"Stale labels/pages and out-of-bounds index must dispatch zero calls");
assert.equal(closedMsgSel,1,"Rejected pages must never be closed");
words.set(strings+13,"T".charCodeAt(0));
context.opReq0CFn=(_,op,param,index)=>{
  answers.push([op,param.address,index]);
  words.set(msg+0x3444,2);
  return 1;
};
assert.equal(context.executeOnMainThread({op:"answer_msgsel",option_index:1,identity}).ok,true);
assert.equal(closedMsgSel,1,"A synchronous new page must remain visible");
assert.equal(words.get(msg+4),0x80000000);
// Native ToggleHorse (0x06, 1, 0) and ActionPoint (0x00C56CB0) validation.
const horseRes = context.executeOnMainThread({op:"toggle_horse"});
assert.equal(horseRes.ok, true);
assert.deepEqual(calls.at(-1), ["engine", 0x06, 1, 0]);
// TCVN3 hex for "Liệp Hộ,talk": L(4c) i(69) ệ(d6) p(70) ' '(20) H(48) ộ(e9) ,(2c) t(74) a(61) l(6c) k(6b)
const apHex = "4c69d6702048e92c74616c6b";
const apRes = context.executeOnMainThread({op:"action_point", arg_hex: apHex});
assert.equal(apRes.ok, true);
const lastScript = calls.at(-1);
assert.equal(lastScript[0], "script");
assert.deepEqual(lastScript[1], [...Buffer.from("ActionPoint('"), 0x4c,0x69,0xd6,0x70,0x20,0x48,0xe9,0x2c,0x74,0x61,0x6c,0x6b, ...Buffer.from("')")]);
assert.equal(context.executeOnMainThread({op:"action_point", arg_hex:"27"}).ok, false);
assert.equal(context.executeOnMainThread({op:"action_point", arg_hex:"00"}).ok, false);
// Aligned-endpoint dead-zone guard: steps whose aligned endpoint is < 128 MPS
// (including 31 MPS and 37 MPS same-tile hops) use exact op 0x03 instead of no-op 0x34.
words.set(self+0x323C, 59329);
words.set(self+0x3240, 103362);
context.lastAutoMoveKey = "";
const shortEscape = context.executeOnMainThread({op:"walk_to",coordinate_space:"mps",x_mps:59376,y_mps:103376});
assert.equal(shortEscape.ok, true);
assert.equal(shortEscape.uoper, 0x03);
words.set(self+0x323C, 58948);
words.set(self+0x3240, 104152);
const cornerEscape = context.executeOnMainThread({op:"walk_to",coordinate_space:"mps",x_mps:58992,y_mps:104144});
assert.equal(cornerEscape.ok, true);
assert.equal(cornerEscape.uoper, 0x03);
console.log("PASS: B10 live path option/sequence, moving dedup, MsgSel page/label races, ToggleHorse, ActionPoint, ShortEscape.");
