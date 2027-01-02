import { constants, createCipheriv, createDecipheriv, createPublicKey, publicEncrypt, randomBytes } from 'node:crypto';
import { EventEmitter } from 'node:events';
import { connect } from 'node:net';
import { gunzipSync, gzipSync } from 'node:zlib';
import nbt from 'prismarine-nbt';
import { check } from './harness.mjs';

export const PROTOCOLS = {
    'a1.2.0': 3, 'a1.2.0_02': 3, 'a1.2.1_01': 3, 'a1.2.2': 4, 'a1.2.3': 5, 'a1.2.3_04': 5, 'a1.2.4_01': 6, 'a1.2.5': 6, 'a1.2.6': 6,
    'b1.0': 7, 'b1.0_01': 7, 'b1.0.2': 7, 'b1.1': 7, 'b1.1_01': 7, 'b1.1_02': 8, 'b1.2': 8, 'b1.2_01': 8, 'b1.2_02': 8, 'b1.3': 9, 'b1.3_01': 9, 'b1.4': 10, 'b1.4_01': 10, 'b1.5': 11, 'b1.5_01': 11, 'b1.6': 13, 'b1.6.6': 13, 'b1.7': 14, 'b1.7.2': 14, 'b1.7.3': 14, 'b1.8': 17, 'b1.8.1': 17, '1.0': 22, '1.0.1': 22, '1.1': 23, '1.2.1': 28, '1.2.2': 28, '1.2.3': 28, '1.2.4': 29, '1.2.5': 29,
    '1.3': 39, '1.3.1': 39, '1.3.2': 39,
    '1.4': 47, '1.4.1': 47, '1.4.2': 47, '1.4.3': 48, '1.4.4': 49, '1.4.5': 49, '1.4.6': 51, '1.4.7': 51,
    '1.5': 60, '1.5.1': 60, '1.5.2': 61, '1.6.1': 73, '1.6.2': 74, '1.6.4': 78
};

const MOVE = 'x:double stance:double y:double z:double';
const SIGN = 'location:tall text1:text text2:text text3:text text4:text';
const CLICK = 'windowId:byte slot:short mouseButton:byte action:short mode:byte item:slot';

const FROM_SERVER = {
    0x00: 'keep_alive keepAliveId:int',
    0x01: 'login entityId:int levelType:text gameMode:byte dimension:byte difficulty:byte height:byte maxPlayers:byte',
    0x03: 'chat message:text',
    0x04: 'update_time age:long time:long',
    0x05: 'entity_equipment entityId:int slot:short item:slot',
    0x06: 'spawn_position location:wide',
    0x08: 'update_health health:float food:short foodSaturation:float',
    0x09: 'respawn dimension:int difficulty:byte gamemode:byte height:short levelType:text',
    0x0a: 'flying onGround:bool',
    0x0d: 'position x:double y:double stance:double z:double yaw:float pitch:float onGround:bool',
    0x10: 'held_item_slot slot:short',
    0x11: 'bed entityId:int unused:byte location:block',
    0x12: 'animation entityId:int animation:byte',
    0x14: 'named_entity_spawn entityId:int playerName:text x:int y:int z:int yaw:byte pitch:byte currentItem:short metadata:metadata',
    0x16: 'collect collectedEntityId:int collectorEntityId:int',
    0x17: 'spawn_entity entityId:int type:byte x:int y:int z:int pitch:byte yaw:byte objectData:object',
    0x18: 'spawn_entity_living entityId:int type:byte x:int y:int z:int yaw:byte pitch:byte headPitch:byte velocity:motion metadata:metadata',
    0x19: 'spawn_entity_painting entityId:int title:text location:wide direction:int',
    0x1a: 'spawn_entity_experience_orb entityId:int x:int y:int z:int count:short',
    0x1c: 'entity_velocity entityId:int velocity:motion',
    0x1d: 'entity_destroy entityIds:ids',
    0x1e: 'entity entityId:int',
    0x1f: 'rel_entity_move entityId:int dX:byte dY:byte dZ:byte',
    0x20: 'entity_look entityId:int yaw:byte pitch:byte',
    0x21: 'entity_move_look entityId:int dX:byte dY:byte dZ:byte yaw:byte pitch:byte',
    0x22: 'entity_teleport entityId:int x:int y:int z:int yaw:byte pitch:byte',
    0x23: 'entity_head_rotation entityId:int headYaw:byte',
    0x26: 'entity_status entityId:int entityStatus:byte',
    0x27: 'attach_entity entityId:int vehicleId:int leash:bool',
    0x28: 'entity_metadata entityId:int metadata:metadata',
    0x29: 'entity_effect entityId:int effectId:byte amplifier:byte duration:short',
    0x2a: 'remove_entity_effect entityId:int effectId:byte',
    0x2b: 'experience experienceBar:float level:short totalExperience:short',
    0x2c: 'update_attributes entityId:int properties:attributes',
    0x33: 'map_chunk x:int z:int groundUp:bool bitMap:ushort addBitMap:ushort compressedChunkData:data',
    0x34: 'multi_block_change chunkX:int chunkZ:int recordCount:short data:data',
    0x35: 'block_change location:block type:short metadata:byte',
    0x36: 'block_action location:tall byte1:byte byte2:byte blockId:short',
    0x37: 'block_break_animation entityId:int location:wide destroyStage:byte',
    0x38: 'map_chunk_bulk data:bulk',
    0x3c: 'explosion x:double y:double z:double radius:float affectedBlockOffsets:offsets playerMotionX:float playerMotionY:float playerMotionZ:float',
    0x3d: 'world_event effectId:int location:block data:int global:bool',
    0x3e: 'named_sound_effect soundName:text x:int y:int z:int volume:float pitch:byte',
    0x3f: 'world_particles particleName:text x:float y:float z:float offsetX:float offsetY:float offsetZ:float particleData:float particles:int',
    0x46: 'game_state_change reason:byte gameMode:byte',
    0x47: 'spawn_entity_weather entityId:int type:byte x:int y:int z:int',
    0x64: 'open_window windowId:byte inventoryType:byte windowTitle:text slotCount:byte useProvidedTitle:bool entityId:horse',
    0x65: 'close_window windowId:byte',
    0x67: 'set_slot windowId:byte slot:short item:slot',
    0x68: 'window_items windowId:byte items:slots',
    0x69: 'craft_progress_bar windowId:byte property:short value:short',
    0x6a: 'transaction windowId:byte action:short accepted:bool',
    0x6b: 'set_creative_slot slot:short item:slot',
    0x82: `update_sign ${SIGN}`,
    0x83: 'map item:short itemDamage:short data:bytes',
    0x84: 'tile_entity_data location:tall action:byte nbtData:nbt',
    0x85: 'open_sign_entity kind:byte location:wide',
    0xc8: 'statistics statistic:int amount:int',
    0xc9: 'player_info playerName:text online:bool ping:short',
    0xca: 'abilities flags:byte flyingSpeed:float walkingSpeed:float',
    0xcb: 'tab_complete text:text',
    0xce: 'scoreboard_objective name:text displayText:text action:byte',
    0xcf: 'scoreboard_score itemName:text action:byte rest:score',
    0xd0: 'scoreboard_display_objective position:byte name:text',
    0xd1: 'scoreboard_team team:text mode:byte rest:team',
    0xfa: 'custom_payload channel:text data:bytes',
    0xfc: 'encrypted sharedSecret:bytes verifyToken:bytes',
    0xfd: 'encryption_begin serverId:text publicKey:bytes verifyToken:bytes',
    0xff: 'kick_disconnect reason:text'
};

const FROM_1_5 = {
    ...FROM_SERVER,
    0x08: 'update_health health:short food:short foodSaturation:float',
    0x27: 'attach_entity entityId:int vehicleId:int',
    0x64: 'open_window windowId:byte inventoryType:byte windowTitle:text slotCount:byte useProvidedTitle:bool',
    0xc8: 'statistics statistic:int amount:byte',
    0xca: 'abilities flags:byte flyingSpeed:byte walkingSpeed:byte'
};
delete FROM_1_5[0x2c];
delete FROM_1_5[0x85];

const FROM_1_4_7 = {
    ...FROM_1_5,
    0x64: 'open_window windowId:byte inventoryType:byte windowTitle:text slotCount:byte'
};
[0x3f, 0xce, 0xcf, 0xd0, 0xd1].forEach(id => delete FROM_1_4_7[id]);

const FROM_1_4_5 = {
    ...FROM_1_4_7,
    0x15: 'spawn_item entityId:int item:slot x:int y:int z:int yaw:byte pitch:byte roll:byte',
    0x17: 'spawn_entity entityId:int type:byte x:int y:int z:int objectData:object',
    0x38: 'map_chunk_bulk data:oldBulk'
};
delete FROM_1_4_5[0x10];

const FROM_1_4_2 = {
    ...FROM_1_4_5,
    0x83: 'map item:short itemDamage:short data:shortBytes'
};

const FROM_1_3 = {
    ...FROM_1_4_2,
    0x04: 'update_time time:long',
    0x15: 'spawn_item entityId:int item:shownItem x:int y:int z:int yaw:byte pitch:byte roll:byte',
    0x3d: 'world_event effectId:int location:block data:int'
};

const FROM_1_2 = {
    ...FROM_1_3,
    0x01: 'login entityId:int unused:text levelType:text gameMode:int dimension:int difficulty:byte height:byte maxPlayers:byte',
    0x02: 'handshake serverId:text',
    0x05: 'entity_equipment entityId:int slot:short item:bareItem',
    0x14: 'named_entity_spawn entityId:int playerName:text x:int y:int z:int yaw:byte pitch:byte currentItem:short',
    0x18: 'spawn_entity_living entityId:int type:byte x:int y:int z:int yaw:byte pitch:byte headPitch:byte metadata:metadata',
    0x1d: 'entity_destroy entityIds:oneId',
    0x32: 'room_for_chunk x:int z:int loaded:bool',
    0x33: 'map_chunk x:int z:int groundUp:bool bitMap:ushort addBitMap:ushort compressedChunkData:oldData',
    0x35: 'block_change location:block type:ubyte metadata:byte',
    0x36: 'block_action location:tall byte1:byte byte2:byte',
    0x3c: 'explosion x:double y:double z:double radius:float affectedBlockOffsets:offsets',
    0x84: 'tile_entity_data location:tall action:byte first:int second:int third:int',
    0xca: 'abilities invulnerable:bool flying:bool mayFly:bool creative:bool'
};
[0x37, 0x38, 0x3e, 0xcb, 0xfc, 0xfd].forEach(id => delete FROM_1_2[id]);

const FROM_1_2_3 = { ...FROM_1_2 };
delete FROM_1_2_3[0xca];

const LEVEL = 'dimension:byte difficulty:byte gamemode:byte height:short seed:long levelType:text';
const LOGIN = 'seed:long levelType:text gameMode:int dimension:byte difficulty:byte height:byte maxPlayers:byte';

const FROM_1_1 = {
    ...FROM_1_2_3,
    0x01: `login entityId:int unused:text ${LOGIN}`,
    0x09: `respawn ${LEVEL}`,
    0x18: 'spawn_entity_living entityId:int type:byte x:int y:int z:int yaw:byte pitch:byte metadata:metadata',
    0x33: 'map_chunk x:int y:short z:int width:ubyte height:ubyte depth:ubyte compressedChunkData:data',
    0x34: 'multi_block_change chunkX:int chunkZ:int records:changes'
};
[0x23, 0x84].forEach(id => delete FROM_1_1[id]);

const typeless = fields => fields.replace(' levelType:text', '');
const FROM_1_0 = {
    ...FROM_1_1,
    0x01: typeless(FROM_1_1[0x01]),
    0x09: typeless(FROM_1_1[0x09])
};
delete FROM_1_0[0xfa];

const FROM_BETA = {
    ...FROM_1_0,
    0x2b: 'experience points:byte level:byte totalExperience:short',
    0x6b: 'set_creative_slot slot:short item:wideItem'
};

const FROM_1_7 = {
    ...FROM_BETA,
    0x00: 'keep_alive',
    0x01: 'login entityId:int unused:text seed:long dimension:byte',
    0x08: 'update_health health:short',
    0x09: 'respawn dimension:byte',
    0x46: 'game_state_change reason:byte',
    0x64: 'open_window windowId:byte inventoryType:byte windowTitle:narrow slotCount:byte'
};
[0x1a, 0x29, 0x2a, 0x2b, 0x6b, 0xc9].forEach(id => delete FROM_1_7[id]);

const FROM_1_5_BETA = {
    ...FROM_1_7,
    0x09: 'respawn',
    0x17: 'spawn_entity entityId:int type:byte x:int y:int z:int'
};
[0x3d, 0x83].forEach(id => delete FROM_1_5_BETA[id]);

const FROM_1_4_BETA = {
    ...FROM_1_5_BETA,
    0x01: 'login entityId:int unused:text password:text seed:long dimension:byte'
};
[0x46, 0x47, 0xc8].forEach(id => delete FROM_1_4_BETA[id]);

const FROM_1_2_BETA = { ...FROM_1_4_BETA };
delete FROM_1_2_BETA[0x11];

const FROM_1_1_BETA = {
    ...FROM_1_2_BETA,
    0x05: 'entity_equipment entityId:int slot:short item:lone',
    0x15: 'spawn_item entityId:int item:lean x:int y:int z:int yaw:byte pitch:byte roll:byte',
    0x18: 'spawn_entity_living entityId:int type:byte x:int y:int z:int yaw:byte pitch:byte',
    0x67: 'set_slot windowId:byte slot:short item:smallSlot'
};
[0x19, 0x28, 0x36].forEach(id => delete FROM_1_1_BETA[id]);

const FROM_ALPHA = {
    ...FROM_1_1_BETA,
    0x05: 'pockets part:int items:slots',
    0x08: 'update_health health:byte',
    0x10: 'hand entityId:int item:short',
    0x11: 'gain item:slot',
    0x3b: 'tile_entity_data location:tall nbtData:nbt'
};
[0x64, 0x65, 0x67, 0x68, 0x69, 0x6a, 0x82].forEach(id => delete FROM_ALPHA[id]);

const FROM_1_2_3_ALPHA = { ...FROM_ALPHA };
delete FROM_1_2_3_ALPHA[0x3c];

const FROM_1_2_2_ALPHA = { ...FROM_1_2_3_ALPHA };
[0x08, 0x09, 0x26].forEach(id => delete FROM_1_2_2_ALPHA[id]);

const FROM_1_2_1_ALPHA = { ...FROM_1_2_2_ALPHA };
[0x1c, 0x27].forEach(id => delete FROM_1_2_1_ALPHA[id]);

const TO_SERVER = {
    keep_alive: '0x00 keepAliveId:int',
    set_protocol: '0x02 protocolVersion:byte username:text serverHost:text serverPort:int',
    chat: '0x03 message:text',
    use_entity: '0x07 user:int target:int mouse:byte',
    flying: '0x0a onGround:bool',
    position: `0x0b ${MOVE} onGround:bool`,
    look: '0x0c yaw:float pitch:float onGround:bool',
    position_look: `0x0d ${MOVE} yaw:float pitch:float onGround:bool`,
    block_dig: '0x0e status:byte location:block face:byte',
    block_place: '0x0f location:block direction:byte heldItem:slot cursorX:byte cursorY:byte cursorZ:byte',
    held_item_slot: '0x10 slotId:short',
    arm_animation: '0x12 entityId:int animation:byte',
    entity_action: '0x13 entityId:int actionId:byte jumpBoost:int',
    steer_vehicle: '0x1b sideways:float forward:float jump:bool unmount:bool',
    close_window: '0x65 windowId:byte',
    window_click: `0x66 ${CLICK}`,
    transaction: '0x6a windowId:byte action:short accepted:bool',
    set_creative_slot: '0x6b slot:short item:slot',
    enchant_item: '0x6c windowId:byte enchantment:byte',
    update_sign: `0x82 ${SIGN}`,
    abilities: '0xca flags:byte flyingSpeed:float walkingSpeed:float',
    tab_complete: '0xcb text:text',
    settings: '0xcc locale:text viewDistance:byte chatFlags:byte difficulty:byte showCape:bool',
    client_command: '0xcd payload:byte',
    custom_payload: '0xfa channel:text data:bytes',
    encrypted: '0xfc sharedSecret:bytes verifyToken:bytes'
};

const TO_1_5 = {
    ...TO_SERVER,
    entity_action: '0x13 entityId:int actionId:byte',
    abilities: '0xca flags:byte flyingSpeed:byte walkingSpeed:byte'
};
delete TO_1_5.steer_vehicle;

const TO_1_2 = {
    ...TO_1_5,
    login: '0x01 protocolVersion:int username:text unused:text gameMode:int dimension:int difficulty:byte height:byte maxPlayers:byte',
    set_protocol: '0x02 greeting:text',
    client_command: '0x09 dimension:int difficulty:byte gamemode:byte height:short levelType:text',
    block_place: '0x0f location:block direction:byte heldItem:slot',
    abilities: '0xca invulnerable:bool flying:bool mayFly:bool creative:bool'
};
['tab_complete', 'settings', 'encrypted'].forEach(name => delete TO_1_2[name]);

const TO_1_1 = {
    ...TO_1_2,
    login: `0x01 protocolVersion:int username:text ${LOGIN}`,
    client_command: `0x09 ${LEVEL}`
};
delete TO_1_1.abilities;

const TO_1_0 = {
    ...TO_1_1,
    login: typeless(TO_1_1.login),
    client_command: typeless(TO_1_1.client_command)
};
delete TO_1_0.custom_payload;

const TO_BETA = { ...TO_1_0, set_creative_slot: '0x6b slot:short item:wideItem' };
delete TO_BETA.enchant_item;

const TO_1_7 = {
    ...TO_BETA,
    keep_alive: '0x00',
    login: '0x01 protocolVersion:int username:text seed:long dimension:byte',
    client_command: '0x09 dimension:byte'
};
delete TO_1_7.set_creative_slot;

const TO_1_5_BETA = { ...TO_1_7, client_command: '0x09' };

const TO_1_4_BETA = {
    ...TO_1_5_BETA,
    login: '0x01 protocolVersion:int username:text password:text seed:long dimension:byte',
    window_click: '0x66 windowId:byte slot:short mouseButton:byte action:short item:slot'
};

const TO_1_1_BETA = {
    ...TO_1_4_BETA,
    block_place: '0x0f location:block direction:byte heldItem:smallSlot',
    window_click: '0x66 windowId:byte slot:short mouseButton:byte action:short item:smallSlot'
};
delete TO_1_1_BETA.entity_action;

const TO_ALPHA = {
    ...TO_1_1_BETA,
    block_place: '0x0f heldItem:lone location:block direction:byte',
    hand: '0x10 entityId:int item:short',
    pockets: '0x05 part:int items:slots',
    throw_item: '0x15 entityId:int item:lean x:int y:int z:int yaw:byte pitch:byte roll:byte',
    tile_entity_data: '0x3b location:tall nbtData:tag'
};
['held_item_slot', 'close_window', 'window_click', 'transaction', 'update_sign'].forEach(name => delete TO_ALPHA[name]);

const TO_1_2_2_ALPHA = { ...TO_ALPHA, use_entity: '0x07 user:int target:int' };
delete TO_1_2_2_ALPHA.client_command;

const TO_1_2_1_ALPHA = { ...TO_1_2_2_ALPHA };
delete TO_1_2_1_ALPHA.use_entity;

const DIALECTS = [[78, FROM_SERVER], [61, FROM_1_5], [51, FROM_1_4_7], [49, FROM_1_4_5], [48, FROM_1_4_2], [39, FROM_1_3],
    [29, FROM_1_2], [28, FROM_1_2_3], [23, FROM_1_1], [22, FROM_1_0],
    [17, FROM_BETA], [14, FROM_1_7], [11, FROM_1_5_BETA], [10, FROM_1_4_BETA], [8, FROM_1_2_BETA], [7, FROM_1_1_BETA],
    [6, FROM_ALPHA], [5, FROM_1_2_3_ALPHA], [4, FROM_1_2_2_ALPHA], [3, FROM_1_2_1_ALPHA]];
const SPEECHES = [[78, TO_SERVER], [61, TO_1_5], [29, TO_1_2], [23, TO_1_1], [22, TO_1_0], [17, TO_BETA], [14, TO_1_7], [11, TO_1_5_BETA], [10, TO_1_4_BETA], [7, TO_1_1_BETA],
    [6, TO_ALPHA], [4, TO_1_2_2_ALPHA], [3, TO_1_2_1_ALPHA]];

export const isFive = version => PROTOCOLS[version] < 72;
export const isFour = version => PROTOCOLS[version] < 60;
export const isThree = version => PROTOCOLS[version] < 40;
export const isTwo = version => PROTOCOLS[version] < 30;
export const isOne = version => PROTOCOLS[version] < 24;
export const isBeta = version => PROTOCOLS[version] < 18;
export const isEarly = version => PROTOCOLS[version] < 15;
export const isSixth = version => PROTOCOLS[version] < 14;
export const isFifth = version => PROTOCOLS[version] < 13;
export const isFourth = version => PROTOCOLS[version] < 11;
export const isOldest = version => PROTOCOLS[version] < 10;
export const isSecond = version => PROTOCOLS[version] < 9;
export const isFirst = version => PROTOCOLS[version] !== undefined && /^(a|b1\.[01])/.test(version);
export const isAlpha = version => PROTOCOLS[version] < 7;
const speech = version => isFirst(version) ? Math.min(PROTOCOLS[version], 7) : PROTOCOLS[version];
const pick = (list, version = '1.6.4') => list.findLast(([newest]) => speech(version) <= newest)[1];
const fields = spec => spec.split(' ').slice(1).map(field => field.split(':'));
const times = (count, read) => Array.from({ length: count }, read);

class Reader {
    constructor(data, version) {
        this.data = data;
        this.pos = 0;
        this.modifiers = PROTOCOLS[version] > 73;
        this.specs = pick(DIALECTS, version);
        this.tagsShownItems = !(PROTOCOLS[version] < 48);
        this.known = {};
        this.tagsAll = !isTwo(version);
        this.tagsNone = isBeta(version);
        this.text = isFourth(version) ? this.narrow : this.text;
        this.longestTitle = [32, 16][Number(isOne(version))];
    }

    take(len) {
        if(this.pos + len > this.data.length) {
            throw new RangeError('more to come');
        }

        this.pos += len;
        return this.data.subarray(this.pos - len, this.pos);
    }

    byte = () => this.take(1).readInt8();
    bool = () => this.take(1)[0] !== 0;
    short = () => this.take(2).readInt16BE();
    ubyte = () => this.take(1)[0];
    ushort = () => this.take(2).readUInt16BE();
    int = () => this.take(4).readInt32BE();
    long = () => this.take(8).readBigInt64BE();
    float = () => this.take(4).readFloatBE();
    double = () => this.take(8).readDoubleBE();
    text = () => Buffer.from(this.take(this.short() * 2)).swap16().toString('utf16le');
    narrow = () => this.take(this.short()).toString();
    bytes = () => this.take(this.short());
    shortBytes = () => this.take(this.take(1)[0]);
    data32 = () => this.take(this.int());
    oldData = () => this.take(this.int() + 4).subarray(4);
    oneId = () => [this.int()];
    block = () => ({ x: this.int(), y: this.take(1)[0], z: this.int() });
    tall = () => ({ x: this.int(), y: this.short(), z: this.int() });
    wide = () => ({ x: this.int(), y: this.int(), z: this.int() });
    motion = () => ({ x: this.short(), y: this.short(), z: this.short() });
    ids = () => times(this.byte(), this.int);
    slots = () => times(this.short(), this.slot);
    changes() {
        const count = this.short();
        const spots = times(count, this.ushort);
        const ids = times(count, this.ubyte);
        const metas = times(count, this.ubyte);

        return spots.map((spot, idx) => ({ x: spot >> 12, y: spot & 255, z: spot >> 8 & 15, id: ids[idx], meta: metas[idx] }));
    }

    offsets = () => times(this.int(), () => [this.byte(), this.byte(), this.byte()]);
    horse = () => this.known.inventoryType === 11 ? this.int() : undefined;
    score = () => this.known.action === 1 ? undefined : { scoreName: this.text(), value: this.int() };

    nbt() {
        const len = this.short();

        return len < 0 ? undefined : nbt.parseUncompressed(gunzipSync(this.take(len)));
    }

    lone = () => ({ blockId: this.short() });
    lean = () => ({ blockId: this.short(), itemCount: this.byte() });

    smallSlot() {
        const blockId = this.short();

        return blockId < 0 ? { blockId } : { blockId, itemCount: this.byte(), itemDamage: this.byte() };
    }

    bareItem = () => ({ blockId: this.short(), itemDamage: this.short() });

    shownItem = () => this.slot(this.tagsShownItems);

    slot = (tagged = true) => {
        const blockId = this.short();
        if(blockId < 0) {
            return { blockId };
        }

        const ret = { blockId, itemCount: this.byte(), itemDamage: this.short() };

        return tagged && !this.tagsNone && (this.tagsAll || isDurable(blockId)) ? { ...ret, nbtData: this.nbt() } : ret;
    };

    wideItem = () => ({ blockId: this.short(), itemCount: this.short(), itemDamage: this.short() });

    object() {
        const intField = this.int();

        return intField > 0 ? { intField, velocity: this.motion() } : { intField };
    }

    metadata() {
        const kinds = [this.byte, this.short, this.int, this.float, this.text, this.shownItem, this.wide];
        const ret = [];
        for(let head = this.take(1)[0]; head !== 0x7f; head = this.take(1)[0]) {
            ret.push({ key: head & 31, type: head >> 5, value: kinds[head >> 5]() });
        }

        return ret;
    }

    attributes() {
        const modifier = () => ({ uuid: this.take(16).toString('hex'), amount: this.double(), operation: this.byte() });

        return times(this.int(), () => ({
            key: this.text(), value: this.double(), modifiers: this.modifiers ? times(this.short(), modifier) : []
        }));
    }

    oldBulk = () => this.bulk(true);

    bulk(hidesLight) {
        const count = this.short();
        const size = this.int();
        const skyLightSent = hidesLight || this.bool();
        const compressedChunkData = this.take(size);
        const meta = times(count, () => ({ x: this.int(), z: this.int(), bitMap: this.ushort(), addBitMap: this.ushort() }));

        return { skyLightSent, compressedChunkData, meta };
    }

    team() {
        const { mode } = this.known;
        const ret = {};
        if(mode === 0 || mode === 2) {
            Object.assign(ret, { name: this.text(), prefix: this.text(), suffix: this.text(), friendlyFire: this.byte() });
        }

        if(mode !== 1 && mode !== 2) {
            ret.players = times(this.short(), this.text);
        }

        return ret;
    }

    packet() {
        const id = this.take(1)[0];
        const spec = this.specs[id];
        if(!spec) {
            throw new Error(`unknown packet 0x${id.toString(16)} after ${this.before}`);
        }

        for(const [name, type] of fields(spec)) {
            this.known[name] = this[type === 'data' ? 'data32' : type]();
        }

        const { rest, ...data } = this.known;
        check(!(data.windowTitle?.length > this.longestTitle), `title too long: ${data.windowTitle}`);

        return [spec.split(' ')[0], { ...data, ...rest }];
    }
}

const DURABLE = [[256, 259], [261, 261], [267, 279], [283, 286], [290, 294], [298, 317], [346, 346], [359, 359]];
const isDurable = id => DURABLE.some(([low, high]) => id >= low && id <= high);

const number = (size, method) => value => {
    const ret = Buffer.alloc(size);
    ret[method](value);

    return ret;
};
const byte = value => Buffer.from([value]);
const short = number(2, 'writeInt16BE');
const long = number(8, 'writeBigInt64BE');
const int = number(4, 'writeInt32BE');
const spot = y => value => Buffer.concat([int(value.x), y(value.y), int(value.z)]);

const blob = value => Buffer.concat([short(value.length), value]);
const packed = value => value ? blob(gzipSync(nbt.writeUncompressed(value))) : short(-1);

const WRITERS = {
    byte, short, int,
    long: value => long(BigInt(value)),
    bool: value => byte(value ? 1 : 0),
    float: number(4, 'writeFloatBE'),
    double: number(8, 'writeDoubleBE'),
    text: value => Buffer.concat([short(value.length), Buffer.from(value, 'utf16le').swap16()]),
    bytes: blob,
    lone: item => short(item.blockId),
    lean: item => Buffer.concat([short(item.blockId), byte(item.itemCount)]),
    slots: items => Buffer.concat([short(items.length), ...items.map(item => plainSlot(item ?? { blockId: -1 }))]),
    tag: packed,
    block: spot(byte),
    tall: spot(short),
    wideItem: item => Buffer.concat([item.blockId, item.itemCount ?? 0, item.itemDamage ?? 0].map(short)),
    smallSlot: item => Buffer.concat([short(item.blockId), ...item.blockId < 0 ? [] : [byte(item.itemCount), byte(item.itemDamage & 255)]]),
    slot: item => item.blockId < 0 ? short(-1)
        : Buffer.concat([short(item.blockId), byte(item.itemCount), short(item.itemDamage), packed(item.nbtData)])
};
const plainSlot = item => WRITERS.slot(item).subarray(0, 5);
const bareSlot = item => item.blockId < 0 || isDurable(item.blockId) ? WRITERS.slot(item) : plainSlot(item);

export function pingOld(port) {
    const socket = connect(port, '127.0.0.1', () => socket.write(Buffer.from([0xfe, 1])));

    return new Promise((done, fail) => {
        socket.on('error', fail);
        socket.on('data', data => done(new Reader(data).packet()[1].reason.split('\0')));
    });
}

export class OldClient extends EventEmitter {
    constructor({ host, port, username, version }) {
        super();
        this.buffer = Buffer.alloc(0);
        this.version = version;
        this.socket = connect(port, host, () => {
            const greeting = `${username};${host}:${port}`;
            this.write('set_protocol', { protocolVersion: PROTOCOLS[version], username, serverHost: host, serverPort: port, greeting });
        });
        this.username = username;
        this.socket.on('data', data => this.receive(data));
        this.socket.on('error', error => this.emit('error', error));
        this.socket.on('close', () => this.emit('end'));
    }

    receive(data) {
        this.buffer = Buffer.concat([this.buffer, this.decipher ? this.decipher.update(data) : data]);
        while(this.buffer.length > 0 && !this.broken) {
            const reader = new Reader(this.buffer, this.version);
            reader.before = this.before;
            const packet = this.parse(reader);
            if(!packet) {
                return;
            }

            this.buffer = this.buffer.subarray(reader.pos);
            this.before = packet[0];
            this.handle(...packet);
        }
    }

    parse(reader) {
        try {
            return reader.packet();
        }
        catch(error) {
            if(error instanceof RangeError) {
                return null;
            }

            this.broken = true;
            this.emit('error', error);
        }
    }

    handle(name, data) {
        const own = {
            handshake: () => this.write('login', { protocolVersion: PROTOCOLS[this.version], username: this.username }),
            encryption_begin: () => this.secure(data),
            encrypted: () => {
                this.decipher = createDecipheriv('aes-128-cfb8', this.secret, this.secret);
                this.buffer = this.decipher.update(this.buffer);
                this.cipher = createCipheriv('aes-128-cfb8', this.secret, this.secret);
                this.write('client_command', { payload: 0 });
            },
            keep_alive: () => this.write('keep_alive', data)
        };
        own[name]?.();
        this.emit('packet', data, { name });
    }

    secure({ publicKey, verifyToken }) {
        this.secret = randomBytes(16);
        const key = createPublicKey({ key: publicKey, format: 'der', type: 'spki' });
        const lock = value => publicEncrypt({ key, padding: constants.RSA_PKCS1_PADDING }, value);
        this.write('encrypted', { sharedSecret: lock(this.secret), verifyToken: lock(verifyToken) });
    }

    write(name, data) {
        const spec = pick(SPEECHES, this.version)[name];
        const parts = fields(spec).map(([field, type]) => this.writer(type)(data[field] ?? (type === 'text' ? '' : 0)));
        this.writeRaw(Buffer.concat([byte(Number(spec.split(' ')[0])), ...parts]));
    }

    writer(type) {
        const slots = [[isBeta, plainSlot], [isTwo, bareSlot], [() => true, WRITERS.slot]];

        if(type === 'text' && isFourth(this.version)) {
            return value => blob(Buffer.from(value));
        }

        return type === 'slot' ? slots.find(([matches]) => matches(this.version))[1] : WRITERS[type];
    }

    writeRaw(data) {
        this.socket.write(this.cipher ? this.cipher.update(data) : data);
    }

    end() {
        this.socket.end();
    }
}
