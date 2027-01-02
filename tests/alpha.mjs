import { Server, check, near, run, sleep, until } from './harness.mjs';
import { PROTOCOLS } from './old_client.mjs';
import { OldBot, at, loneChunk, stack, stand } from './old_bot.mjs';

const VERSIONS = ['a1.2.6', 'a1.2.5', 'a1.2.4_01', 'a1.2.3_04', 'a1.2.2', 'a1.2.1_01'];
const version = process.argv[2] ?? 'a1.2.6';
const protocol = PROTOCOLS[version];
const server = new Server(`alpha ${version}`, 25930 + VERSIONS.indexOf(version), {
    top: { version, gamemode: 'survival', difficulty: 'peaceful' }
});
server.speaks = version;
await server.start();

const MAIN = -1;
const SIZES = { [MAIN]: 37, [-2]: 4, [-3]: 4 };
const EYES = Math.fround(1.62);

class AlphaBot extends OldBot {
    read(name, data) {
        super.read(name, data);
        if(name === 'pockets') {
            this.told = { ...this.told, [data.part]: data.items };
        }
    }

    wear(items, part = MAIN) {
        const slots = Array.from({ length: SIZES[part] }, (_, idx) => items[idx]);
        this.client.write('pockets', { part, items: slots });
    }

    async grab(item, count = 1) {
        this.wear([stack(item, count)]);
        this.client.write('hand', { entityId: 0, item });
        await sleep(100);
    }

    face(yaw, pitch) {
        const { x, y, z } = this.pos;
        this.client.write('position_look', { x, stance: y, y: y + 1.62, z, yaw, pitch, onGround: true });
    }

    put(x, y, z, direction, item) {
        this.client.write('block_place', { location: { x, y, z }, direction, heldItem: { blockId: item } });
    }

    swing(item) {
        this.put(-1, 255, -1, -1, item);
    }

    write(x, y, z, id, more) {
        const int = value => ({ type: 'int', value });
        const value = { id: { type: 'string', value: id }, x: int(x), y: int(y), z: int(z), ...more };
        this.client.write('tile_entity_data', { location: { x, y, z }, nbtData: { type: 'compound', name: '', value } });
    }

    async smash(x, y, z, time = 1200) {
        this.dig(0, x, y, z);
        await sleep(time);
        this.dig(2, x, y, z);
    }

    since(from, name, matches = () => true) {
        return this.log.slice(from).filter(([known, data]) => known === name && matches(data)).map(([, data]) => data);
    }
}

const quiet = new AlphaBot(server, 'Quiet');
await until(() => quiet.pos, 'Quiet to join');
quiet.client.write = () => {};
const since = Date.now();
const alice = await new AlphaBot(server, 'Alice').join();
const bob = await new AlphaBot(server, 'Bob').join();
const short = value => ({ type: 'short', value });
const byte = value => ({ type: 'byte', value });
const text = value => ({ type: 'string', value });
const held = items => ({
    Items: {
        type: 'list',
        value: {
            type: 'compound',
            value: items.map(([slot, id, count]) => ({ Slot: byte(slot), id: short(id), Count: byte(count), Damage: short(0) }))
        }
    }
});
const has = async (name, item) => /Found/.test(await server.command(`testfor ${name} {Inventory:[${item}]}`, /Found|not|match/i));
const is = async (x, y, z, block) => /Found/.test(await server.command(`testforblock ${x} ${y} ${z} ${block}`, /block|There is|Found|not/i));
const things = (bot, from, type) => bot.since(from, 'spawn_entity', data => data.type === type);

async function respawn(bot) {
    await bot.next('position', () => bot.client.write('client_command', {}));
    bot.move(bot.pos.x, bot.pos.y, bot.pos.z);
}

const scenarios = [
    ['stands exactly on the ground', async () => {
        const { y, stance } = alice.last('position');
        check(y - stance === EYES || Math.abs(y - stance - EYES) < 1e-12, `${y - stance}`);
    }],
    ['hits only count once the game is ready', async () => {
        if(protocol < 5) {
            return;
        }

        const carl = await new AlphaBot(server, 'Carl').join();
        await stand(server, carl, 30.5, 4, 2.5);
        await stand(server, alice, 30.5, 4, 0.5);
        const from = carl.log.length;
        alice.touch(carl.id, 1);
        await sleep(600);
        const hurt = carl.since(from, 'update_health', data => data.health < 20).length > 0;
        carl.leave();
        check(hurt === (version !== 'a1.2.6'), `hurt: ${hurt}`);
    }],
    ['the server believes what a game says it carries', async () => {
        await alice.next('gain', () => server.command('give Alice diamond 3'), data => data.item.blockId === 264);
        alice.wear([stack(1, 5), , stack(264, 2)]);
        alice.wear([stack(301)], -3);
        await sleep(200);
        check(await has('Alice', '{Slot:2b,Count:2b}'), 'the diamonds');
        check(await has('Alice', '{Slot:100b}'), 'the boots');
        await alice.next('pockets', () => server.command('clear Alice'), data => data.part === MAIN);
        check(alice.told[MAIN].length === SIZES[MAIN] && alice.told[MAIN].every(item => item.blockId === -1), 'nothing left');
    }],
    ['others see what a player holds', async () => {
        const hand = await bob.next('hand', () => alice.grab(276), data => data.entityId === alice.id);
        check(hand.item === 276, JSON.stringify(hand));
    }],
    ['places and digs', async () => {
        await stand(server, alice, 4.5, 4, 4.5);
        await alice.grab(1, 3);
        await bob.next('block_change', () => alice.put(5, 3, 6, 1, 1), data => at(data, 5, 4, 6) && data.type === 1);
        await alice.grab(278);
        await bob.next('block_change', () => alice.smash(5, 4, 6), data => at(data, 5, 4, 6) && data.type === 0);
    }],
    ['a chest holds what the game put in', async () => {
        await alice.grab(54);
        await bob.next('block_change', () => alice.put(3, 3, 6, 1, 54), data => at(data, 3, 4, 6) && data.type === 54);
        const seen = await bob.next('tile_entity_data', () => alice.write(3, 4, 6, 'Chest', held([[4, 264, 5]])), data => at(data, 3, 4, 6) && JSON.stringify(data.nbtData).includes('264'));
        check(seen.nbtData.value.id.value === 'Chest', JSON.stringify(seen.nbtData));
        await alice.grab(279);
        await bob.next('spawn_item', () => alice.smash(3, 4, 6, 2500), data => data.item.blockId === 264);
    }],
    ['a furnace smelts and tells', async () => {
        await alice.grab(61);
        await bob.next('block_change', () => alice.put(1, 3, 6, 1, 61), data => at(data, 1, 4, 6) && data.type === 61);
        await bob.next('block_change', () => alice.write(1, 4, 6, 'Furnace', held([[0, 15, 2], [1, 263, 1]])), data => at(data, 1, 4, 6) && data.type === 62);
        await bob.next('tile_entity_data', () => {}, data => at(data, 1, 4, 6) && JSON.stringify(data.nbtData).includes('265'), 14000);
    }],
    ['a sign keeps its words', async () => {
        await alice.grab(323);
        await bob.next('block_change', () => alice.put(7, 3, 6, 1, 323), data => at(data, 7, 4, 6) && data.type === 63);
        const words = { Text1: text('one'), Text2: text('"two"'), Text3: text(''), Text4: text('{four}') };
        const seen = await bob.next('tile_entity_data', () => alice.write(7, 4, 6, 'Sign', words), data => at(data, 7, 4, 6) && data.nbtData.value.Text1.value === 'one');
        check(seen.nbtData.value.Text4.value === '{four}' && seen.nbtData.value.Text2.value === '"two"', JSON.stringify(seen.nbtData));
    }],
    ['a thrown item can be picked up by others', async () => {
        await stand(server, alice, 10.5, 4, 10.5);
        await stand(server, bob, 13.5, 4, 10.5);
        const spot = { x: 13.5 * 32, y: 5 * 32, z: 10.5 * 32, yaw: 0, pitch: 0, roll: 0 };
        await bob.next('gain', () => alice.client.write('throw_item', { entityId: 9999, item: stack(4, 7), ...spot }), data => data.item.blockId === 4);
    }],
    ['hits hurt from alpha 1.2.3 on', async () => {
        await stand(server, alice, 20.5, 4, 0.5);
        await stand(server, bob, 20.5, 4, 2.5);
        await sleep(3200);
        await alice.grab(267);
        const from = bob.log.length;
        const seen = alice.log.length;
        if(protocol > 3) {
            alice.touch(bob.id, 1);
        }

        await sleep(700);
        const hurt = bob.since(from, 'update_health', data => data.health < 20).length > 0;
        const pushed = bob.since(from, 'entity_velocity', data => data.entityId === bob.id).length > 0;
        const flinched = alice.since(seen, 'entity_status', data => data.entityId === bob.id && data.entityStatus === 2).length > 0;
        const blinked = alice.since(seen, 'animation', data => data.entityId === bob.id && data.animation === 2).length > 0;
        check(hurt === protocol >= 5, `hurt: ${hurt}`);
        check(pushed === protocol >= 6, `pushed: ${pushed}`);
        check(flinched === protocol >= 6 && blinked === (protocol === 5), `seen: ${flinched} ${blinked}`);
    }],
    ['arrows and snowballs fly from alpha 1.2.4 on, eggs never do', async () => {
        await stand(server, alice, 40.5, 4, 0.5);
        alice.face(0, -20);
        alice.wear([stack(261), stack(262, 5)]);
        alice.client.write('hand', { entityId: 0, item: 261 });
        await sleep(150);
        const from = alice.log.length;
        alice.swing(261);
        await sleep(300);
        await alice.grab(332, 5);
        alice.swing(332);
        await sleep(300);
        await alice.grab(344, 5);
        alice.swing(344);
        await sleep(500);
        const count = [60, 61, 62].map(type => things(alice, from, type).length);
        check(count.join() === [Number(protocol > 5), Number(protocol > 5), 0].join(), count.join());
    }],
    ['thin snow gives snowballs from alpha 1.2.5 on', async () => {
        await stand(server, alice, 50.5, 4, 0.5);
        for(const [x, block] of [[50, 'snow_layer'], [52, 'snow']]) {
            await server.command(`setblock ${x} 4 3 ${block}`);
        }

        await alice.grab(277);
        const from = alice.log.length;
        const balls = () => alice.since(from, 'spawn_item', data => data.item.blockId === 332).length;
        await alice.smash(50, 4, 3, 500);
        await sleep(400);
        const thin = balls();
        await alice.smash(52, 4, 3, 500);
        await until(() => balls() === thin + 4, 'four snowballs');
        check(thin === Number(['a1.2.6', 'a1.2.5'].includes(version)), `${thin} from thin snow`);
    }],
    ['leaves never rot', async () => {
        await stand(server, alice, 60.5, 4, 0.5);
        for(let idx = 0; idx < 9; idx++) {
            await server.command(`setblock ${58 + idx % 3} 7 ${3 + Math.floor(idx / 3)} leaves`);
        }

        await server.command('gamerule randomTickSpeed 2000');
        await sleep(4000);
        await server.command('gamerule randomTickSpeed 3');
        for(let idx = 0; idx < 9; idx++) {
            check(await is(58 + idx % 3, 7, 3 + Math.floor(idx / 3), 'leaves'), `leaf ${idx}`);
        }
    }],
    ['rides a cart', async () => {
        if(protocol < 4) {
            return;
        }

        const SITS = { 4: [2, 3], 5: [100, 101], 6: [100, 101] }[protocol];
        await stand(server, alice, 70.5, 4, 0.5);
        await stand(server, bob, 72.5, 4, 0.5);
        await server.command('setblock 70 4 2 rail');
        await alice.grab(328);
        const cart = await alice.next('spawn_entity', () => alice.put(70, 4, 2, 1, 328), data => data.type === 10);
        const sits = state => data => data.entityId === alice.id && data.animation === SITS[state];
        await bob.next('animation', () => alice.touch(cart.entityId), sits(0));
        check(alice.vehicle === cart.entityId, `in ${alice.vehicle}`);
        await bob.next('animation', () => alice.touch(cart.entityId), sits(1));
        await server.command('kill @e[type=MinecartRideable]');
    }],
    ['mobs send nothing an alpha game can not read', async () => {
        await server.command('difficulty 1');
        await server.command('time set 18000');
        await stand(server, alice, 80.5, 4, 0.5);
        const from = alice.log.length;
        for(const [kind, x] of [['Skeleton', 90], ['Zombie', 91], ['Creeper', 97], ['Spider', 93], ['Pig', 82], ['Sheep', 83], ['Cow', 84], ['Chicken', 85]]) {
            await alice.next('spawn_entity_living', () => server.command(`summon ${kind} ${x} 4 12`));
        }

        await server.command('setblock 82 4 12 fire');
        await sleep(4000);
        const mobs = alice.since(from, 'spawn_entity_living').map(({ entityId }) => entityId);
        const hands = alice.since(from, 'hand', data => mobs.includes(data.entityId));
        const KNOWN = { 3: [], 4: [2, 3], 5: [2, 100, 101, 102, 103], 6: [2, 100, 101, 102, 103, 104, 105] }[protocol];
        const odd = alice.since(from, 'animation', data => mobs.includes(data.entityId) && !KNOWN.includes(data.animation));
        const kinds = alice.since(from, 'spawn_entity_living').map(({ type }) => type);
        const farm = kinds.filter(kind => kind > 90).sort().join();
        check(farm === (protocol > 3 ? '91,92,93' : '91,91,91'), `animals ${farm}`);
        check(hands.length === 0 && odd.length === 0, `${hands.length} hands, ${JSON.stringify(odd[0])}`);
        const hurt = alice.since(from, 'update_health', data => data.health < 20).length > 0;
        check(protocol >= 5 || !hurt, 'nobody gets hurt yet');
        await server.command('difficulty 0');
        await server.command('time set 1000');
    }],
    ['dies, drops and comes back', async () => {
        if(protocol < 5) {
            return;
        }

        await stand(server, alice, 110.5, 4, 0.5);
        await stand(server, bob, 114.5, 4, 0.5);
        alice.wear([stack(264, 9)]);
        await sleep(200);
        await bob.next('spawn_item', () => server.command('kill Alice'), data => data.item.blockId === 264);
        const from = alice.log.length;
        await sleep(600);
        const again = alice.since(from, 'update_health').length > 0;
        check(alice.last('update_health').health <= 0, 'dead');
        check(again === ['a1.2.4_01', 'a1.2.3_04'].includes(version), `told again: ${again}`);
        await respawn(alice);
        await until(() => alice.last('update_health').health === 20, 'full health');
    }],
    ['explosions', async () => {
        await stand(server, alice, 130.5, 4, 0.5);
        const from = alice.log.length;
        await server.command('summon PrimedTnt 130 4 14');
        await until(() => alice.since(from, 'block_change', data => data.type === 0).length + alice.since(from, 'multi_block_change').length > 0, 'the hole', 9000);
        await sleep(300);
        check(alice.since(from, 'explosion').length === Number(protocol > 5), 'the explosion');
    }],
    ['refuses other versions', async () => {
        const other = version === 'a1.2.6' ? 'a1.2.2' : 'a1.2.6';
        if(PROTOCOLS[other] === protocol) {
            return;
        }

        const wrong = new AlphaBot(server, 'Dora', other);
        const kick = await until(() => wrong.last('kick_disconnect'), 'the kick');
        check(kick.reason.includes(version), kick.reason);
    }],
    ['waits a while for games that say nothing', async () => {
        await sleep(Math.max(0, 33000 - (Date.now() - since)));
        check(!server.lines.some(line => line.includes('Quiet left')), 'Quiet had to go');
        quiet.leave();
        await until(() => server.lines.some(line => line.includes('Quiet left')), 'Quiet to leave');
    }],
    ['remembers what was carried', async () => {
        alice.wear([stack(264, 6)]);
        await sleep(300);
        alice.leave();
        await sleep(700);
        const again = await new AlphaBot(server, 'Alice').join();
        await until(() => again.told?.[MAIN]?.[0].blockId === 264, 'the diamonds');
        near(again.told[MAIN][0].itemCount, 6, 0, 'diamonds');
        check(!again.last('error'), 'no broken packets');
        again.leave();
    }],
    ['saves the world and reads it back', async () => {
        await stand(server, bob, 4.5, 4, 4.5);
        await bob.grab(54);
        await bob.next('block_change', () => bob.put(3, 3, 8, 1, 54), data => at(data, 3, 4, 8) && data.type === 54);
        bob.write(3, 4, 8, 'Chest', held([[2, 265, 3]]));
        await sleep(300);
        bob.leave();
        await sleep(600);
        check(await server.stop() === 0, 'a clean stop');
        const { TileEntities } = loneChunk(server, 'world', 0, 0);
        const chest = TileEntities.find(({ id, z }) => id === 'Chest' && z === 8);
        check(chest.Items[0].id === 265 && chest.Items[0].Count === 3, JSON.stringify(chest));
        await server.start();
        const carol = await new AlphaBot(server, 'Carol').join();
        const shown = place => data => at(data, ...place);
        const sign = await until(() => carol.since(0, 'tile_entity_data', shown([7, 4, 6]))[0], 'the sign');
        check(sign.nbtData.value.Text1.value === 'one', JSON.stringify(sign.nbtData));
        const again = await until(() => carol.since(0, 'tile_entity_data', shown([3, 4, 8]))[0], 'the chest');
        check(JSON.stringify(again.nbtData).includes('265'), JSON.stringify(again.nbtData));
        carol.leave();
    }]
];

const failed = await run(`alpha ${version}`, scenarios);
const broken = [...alice.log, ...bob.log].filter(([name]) => name === 'error' || name === 'kick_disconnect');
check(broken.length === 0, JSON.stringify(broken));
const code = await server.stop();
process.exit(failed || code ? 1 : 0);
