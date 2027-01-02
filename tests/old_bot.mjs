import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { gunzipSync } from 'node:zlib';
import minecraftData from 'minecraft-data';
import protocol from 'minecraft-protocol';
import nbt from 'prismarine-nbt';
import { sleep, until } from './harness.mjs';
import { OldClient, PROTOCOLS, isAlpha, isFirst, isFive, isSecond } from './old_client.mjs';

const EMPTY = { blockId: -1 };

export function speakLike(version) {
    if(version === '1.7.10' || PROTOCOLS[version]) {
        return;
    }

    const data = minecraftData('1.7');
    const spawn = data.protocol.play.toClient.types.packet_named_entity_spawn;
    data.version.version = 4;
    spawn[1] = spawn[1].filter(({ name }) => name !== 'data');
}

export const stack = (blockId, itemCount = 1, itemDamage = 0) => ({ blockId, itemCount, itemDamage });
export const at = ({ location }, x, y, z) => location.x === x && location.y === y && location.z === z;

export class OldBot {
    constructor(server, username, version = server.speaks ?? '1.7') {
        this.username = username;
        this.version = version;
        this.log = [];
        this.clicks = 0;
        this.window = 0;
        this.slots = {};
        const options = { host: '127.0.0.1', port: server.port, username, version, auth: 'offline' };
        this.client = PROTOCOLS[version] ? new OldClient(options) : protocol.createClient(options);
        this.client.on('packet', (data, meta) => this.read(meta.name, data));
        this.client.on('error', error => this.log.push(['error', error.message]));
    }

    read(name, data) {
        this.log.push([name, data]);
        const readers = {
            login: () => this.id = data.entityId,
            attach_entity: () => this.seat(data),
            position: () => this.move(data.x, data.y - 1.62, data.z),
            open_window: () => this.window = data.windowId,
            window_items: () => data.items.forEach((item, idx) => this.slots[`${data.windowId}:${idx}`] = item),
            set_slot: () => this.slots[`${data.windowId}:${data.slot}`] = data.item
        };
        readers[name]?.();
    }

    seat({ entityId, vehicleId }) {
        if(entityId === this.id) {
            this.vehicle = vehicleId;
        }
    }

    async join() {
        await until(() => this.pos, `${this.username} to join`);
        this.walking = setInterval(() => this.client.write('flying', { onGround: true }), 50);

        return this;
    }

    move(x, y, z, onGround = true) {
        this.pos = { x, y, z };
        this.client.write('position_look', { x, stance: y, y: y + 1.62, z, yaw: 0, pitch: 0, onGround });
    }

    last(name) {
        return this.log.findLast(([known]) => known === name)?.[1];
    }

    async next(name, action, matches = () => true, limit = 6000) {
        const from = this.log.length;
        await action();
        const found = () => this.log.slice(from).find(([known, data]) => known === name && matches(data));

        return (await until(found, name, limit))[1];
    }

    touch(target, mouse = 0) {
        this.client.write('use_entity', { target, mouse });
    }

    steer(forward, unmount = false) {
        if(isFive(this.version)) {
            return this.nudge(forward, unmount);
        }

        this.client.write('steer_vehicle', { sideways: 0, forward, jump: false, unmount });
    }

    nudge(forward, unmount) {
        if(unmount) {
            return this.touch(this.vehicle);
        }

        const look = { yaw: 0, pitch: 0, onGround: false };
        this.client.write('position_look', { x: 0, stance: -999, y: -999, z: forward / 10, ...look });
    }

    crouch(down) {
        if(isFirst(this.version)) {
            return this.client.write('arm_animation', { entityId: this.id, animation: down ? 104 : 105 });
        }

        this.client.write('entity_action', { entityId: this.id, actionId: down ? 1 : 2 });
    }

    use(x, y, z, direction, item = EMPTY) {
        this.client.write('block_place', {
            location: { x, y, z }, direction, heldItem: item, cursorX: 8, cursorY: 8, cursorZ: 8
        });
    }

    dig(status, x, y, z) {
        clearInterval(this.chipping);
        const send = code => this.client.write('block_dig', { status: code, location: { x, y, z }, face: 1 });
        if(!isSecond(this.version)) {
            return send(status);
        }

        send([0, 2, 3, 3, 4, 5][status]);
        if(status === 0) {
            this.chipping = setInterval(() => send(1), 50);
        }
    }

    say(message) {
        this.client.write('chat', { message });
    }

    async click(slot, item = EMPTY, mouseButton = 0, mode = 0) {
        this.clicks += 1;
        const action = this.clicks;
        const answer = await this.next('transaction', () => this.client.write('window_click', {
            windowId: this.window, slot, mouseButton, action, mode, item
        }), data => data.action === action);

        return answer.accepted;
    }

    close() {
        this.client.write('close_window', { windowId: this.window });
        this.window = 0;
    }

    leave() {
        clearInterval(this.walking);
        clearInterval(this.chipping);
        this.client.end();
    }
}

export async function hold(server, bot, name, item, tries = 3) {
    await server.command(`clear ${bot.username}`);
    const alpha = isAlpha(bot.version);
    const ready = ({ slot, item: got }) => (alpha || slot === 36) && got.blockId === item.blockId;
    try {
        await bot.next(alpha ? 'gain' : 'set_slot', () => server.command(`give ${bot.username} ${name}`), ready, 2500);
    } catch(error) {
        if(tries === 1) {
            throw error;
        }

        return hold(server, bot, name, item, tries - 1);
    }

    if(alpha) {
        bot.client.write('hand', { entityId: 0, item: item.blockId });
        await sleep(100);
    }
}

export async function stand(server, bot, x, y, z) {
    await bot.next('position', () => server.command(`tp ${bot.username} ${x} ${y} ${z}`));
    bot.move(x, y, z);
    await sleep(150);
}

export function loneChunk(server, folder, x, z) {
    const part = by => (by & 63).toString(36);
    const file = join(server.folder, folder, part(x), part(z), `c.${x.toString(36)}.${z.toString(36)}.dat`);

    return nbt.simplify(nbt.parseUncompressed(gunzipSync(readFileSync(file)))).Level;
}
