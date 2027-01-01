import { Server, check, run, sleep, until } from './harness.mjs';
import { OldBot, at, hold, speakLike, stack, stand } from './old_bot.mjs';
import { PROTOCOLS, isBeta, isEarly, isFifth, isFirst, isFive, isFour, isFourth, isOldest, isOne, isSecond, isSixth, isThree, isTwo } from './old_client.mjs';

const part = Number(process.argv[2] ?? 0);
const version = ['1.7.10', '1.7.5', '1.6.4', '1.6.1', '1.5.2', '1.4.7', '1.4.2', '1.3.2', '1.2.5', '1.2.3', '1.1', '1.0', 'b1.8.1', 'b1.7.3', 'b1.6.6', 'b1.5_01', 'b1.4_01', 'b1.3_01', 'b1.2_01', 'b1.1_02', 'b1.0.2'][Math.floor(part / 2)];
const ancient = Boolean(PROTOCOLS[version]);
const four = isFour(version);
const WAKES = ancient ? 3 : 2;
const RESPAWN = { payload: ancient ? 1 : 0 };
const top = { version, gamemode: 'survival', difficulty: 'normal' };
const server = new Server(`old_play${part}`, 25730 + part, { top });
server.speaks = ancient ? version : '1.7';
speakLike(version);
await server.start();
const alice = await new OldBot(server, 'Alice').join();
const { client } = alice;

const place = (...lines) => server.process.stdin.write(`${lines.join('\n')}\n`);
const oldest = isOne(version);
const fourth = isFourth(version);
const lamps = [['redstone_lamp', 0, 'lit_redstone_lamp', 0], ['golden_rail', 0, 'golden_rail', 8], ['iron_door', 0, 'iron_door', 4]];
const [dark, darkMeta, lit, litMeta] = lamps[Number(oldest) + Number(fourth)];
const DARK = [dark, darkMeta];
const LIT = [lit, litMeta];
const row = (from, to, line) => Array.from({ length: to - from + 1 }, (_, idx) => line(from + idx));

async function is(x, y, z, block, meta = -1) {
    const answer = await server.command(`testforblock ${x} ${y} ${z} ${block} ${meta}`, /block|There is|Found|not/i);

    return /Found|Successfully|is there/i.test(answer);
}

async function power(x, y, z, on = true) {
    if(!four) {
        return server.command(`setblock ${x} ${y} ${z} ${on ? 'redstone_block' : 'air'}`);
    }

    await server.command(`setblock ${x} ${y - 1} ${z} stone`);

    return server.command(`setblock ${x} ${y} ${z} ${on ? 'redstone_torch 5' : 'air'}`);
}

const becomes = (x, y, z, block, meta) => until(() => is(x, y, z, block, meta), `${block} at ${x} ${y} ${z}`);
const spawns = name => (kind, action, limit) => alice.next(name, action, ({ type }) => type === kind, limit);
const object = spawns('spawn_entity');
const mob = spawns('spawn_entity_living');

async function lamp(x, y, z) {
    await server.command(`setblock ${x} ${y} ${z} ${DARK[0]}`);
    if(fourth) {
        await server.command(`setblock ${x} ${y + 1} ${z} ${DARK[0]} 8`);
    }
}

async function brew(ingredient, damage) {
    const window = alice.window;
    const done = ({ windowId, slot, item }) => windowId === window && slot === 0 && item.itemDamage === damage;
    const from = Object.keys(alice.slots).find(key => {
        const [id, slot] = key.split(':').map(Number);
        return id === window && slot > 3 && alice.slots[key].blockId === ingredient;
    });
    const spot = Number(from.split(':')[1]);
    await alice.click(spot, alice.slots[from]);
    const ready = alice.next('set_slot', () => {}, done, 35000);
    await alice.click(3);
    const start = Date.now();
    await ready;
    const took = Math.round((Date.now() - start) / 10000);
    check(took === (version === '1.0' ? 3 : 2), `took ${took}0 seconds`);
}

const play = [
    ['brews a speed potion', async () => {
        await server.command('setblock 2 4 2 brewing_stand');
        await stand(server, alice, 1.5, 4, 0.5);
        await hold(server, alice, 'potion', stack(373));
        await server.command('give Alice nether_wart');
        await server.command('give Alice sugar');
        await alice.next('window_items', () => alice.use(2, 4, 2, 1, stack(373)), ({ windowId }) => windowId > 0);
        const bottle = Object.entries(alice.slots).find(([key, item]) => {
            return key.startsWith(`${alice.window}:`) && item.blockId === 373;
        });
        await alice.click(Number(bottle[0].split(':')[1]), bottle[1]);
        await alice.click(0);
        await brew(372, 16);
        await brew(353, 8194);
        alice.close();
    }],
    ['pushes and pulls with pistons', async () => {
        for(const [piston, kept] of [['sticky_piston', 'stone'], ['piston', 'air']]) {
            await server.command(`setblock 0 5 20 ${piston} 5`);
            await server.command('setblock 1 5 20 stone');
            await alice.next('block_action', () => power(-1, 5, 20), data => at(data, 0, 5, 20) && data.byte1 === 0);
            await becomes(2, 5, 20, 'stone');
            await power(-1, 5, 20, false);
            await sleep(500);
            check(await is(1, 5, 20, kept), `${piston} leaves ${kept}`);
            await server.command('setblock 2 5 20 air');
            await server.command('setblock 1 5 20 air');
        }
    }],
    ['a piston moves twelve blocks, not thirteen', async () => {
        await server.command('setblock 0 5 24 piston 5');
        place(...row(1, 12, x => `setblock ${x} 5 24 stone`));
        await power(-1, 5, 24);
        await becomes(13, 5, 24, 'stone');
        await server.command('setblock 0 5 27 piston 5');
        place(...row(1, 13, x => `setblock ${x} 5 27 stone`));
        await power(-1, 5, 27);
        await sleep(500);
        check(await is(14, 5, 27, 'air') && await is(1, 5, 27, 'stone'), 'nothing moved');
    }],
    ['redstone runs through levers, repeaters and comparators', async () => {
        await stand(server, alice, 1.5, 4, 29.5);
        await server.command('setblock 0 4 31 lever 5');
        await server.command('setblock 1 4 31 redstone_wire');
        await server.command(`setblock 2 4 31 ${isSecond(version) ? 'redstone_wire' : 'unpowered_repeater 1'}`);
        await server.command(`setblock 3 4 31 ${four ? 'redstone_wire' : 'unpowered_comparator 1'}`);
        await lamp(4, 4, 31);
        alice.use(0, 4, 31, 1);
        await becomes(1, 4, 31, 'redstone_wire', 15);
        await becomes(4, 4, 31, ...LIT);
        alice.use(0, 4, 31, 1);
        await becomes(4, 4, 31, ...DARK);
    }],
    ['a pressure plate and a button work', async () => {
        await server.command('setblock 10 4 31 stone_pressure_plate');
        await lamp(11, 4, 31);
        await stand(server, alice, 10.5, 4, 31.5);
        await becomes(11, 4, 31, ...LIT);
        await stand(server, alice, 13.5, 4, 29.5);
        await becomes(11, 4, 31, ...DARK);
        await server.command('setblock 14 4 31 stone');
        await server.command('setblock 14 4 30 stone_button 4');
        alice.use(14, 4, 30, 2);
        await becomes(14, 4, 30, 'stone_button', 12);
        await becomes(14, 4, 30, 'stone_button', 4);
    }],
    ['a hopper feeds a chest and a dispenser shoots', async () => {
        if(!four) {
            await server.command('setblock 0 4 36 chest');
            await server.command('setblock 0 5 36 hopper');
            await server.command('summon Item 0.5 6.2 36.5 {Item:{id:264,Count:2b,Damage:0}}');
            await sleep(2500);
            await server.command('testforblock 0 4 36 chest -1 {Items:[{id:264}]}', /Found|Successfully|is there/i);
        }

        await server.command('setblock 4 4 36 dispenser 3 replace {Items:[{Slot:0b,id:262,Count:3b,Damage:0}]}');
        await object(60, () => power(5, 4, 36));
    }],
    ['a tripwire powers its hooks', async () => {
        place('setblock 19 5 36 stone', 'setblock 26 5 36 stone');
        place('setblock 20 5 36 tripwire_hook 3', 'setblock 25 5 36 tripwire_hook 1');
        place(...row(21, 24, x => `setblock ${x} 5 36 tripwire`));
        await becomes(25, 5, 36, 'tripwire_hook', 5);
        await server.command('summon Item 22.5 5.05 36.5 {Item:{id:1,Count:1b,Damage:0}}');
        await becomes(25, 5, 36, 'tripwire_hook', 13);
    }],
    ['sleeps through the night and wakes up at the bed', async () => {
        await server.command('setblock 30 4 30 bed 0');
        await server.command('setblock 30 4 31 bed 8');
        await stand(server, alice, 31.5, 4, 30.5);
        await server.command('time set 1000');
        const from = alice.log.length;
        alice.use(30, 4, 30, 1);
        await sleep(300);
        const answers = alice.log.slice(from).filter(([name]) => name === 'chat' || name === 'bed');
        check(answers.length === Number(!isFifth(version)) && answers.every(([, { message }]) => /night/.test(message)), JSON.stringify(answers));
        await server.command('time set 14000');
        await alice.next('bed', () => alice.use(30, 4, 30, 1), ({ entityId }) => entityId === alice.id);
        await alice.next('animation', () => {}, ({ entityId, animation }) => entityId === alice.id && animation === WAKES, 9000);
        const { time } = await alice.next('update_time', () => {});
        check(Math.abs(Number(time)) % 24000 < 1000, `it is ${time}`);
        await alice.next('update_health', () => server.command('kill Alice'), ({ health }) => health <= 0);
        await alice.next('position', () => client.write('client_command', RESPAWN));
        const home = isOldest(version) ? Math.hypot(alice.pos.x, alice.pos.z) < 20 : Math.hypot(alice.pos.x - 29.5, alice.pos.z - 30.5) < 0.05;
        check(home, JSON.stringify(alice.pos));
    }],
    ['commands answer', async () => {
        const lines = [
            ['scoreboard objectives add kills dummy', /kills/], ['scoreboard players set Alice kills 5', /5/],
            ['scoreboard objectives setdisplay sidebar kills', /Changed/], ['scoreboard teams add red', /red/],
            ['scoreboard teams join red Alice', /Alice|red/], ['testfor @a[score_kills_min=5,team=red]', /Found|Alice/],
            ['testfor @a[score_kills_min=6]', /Nobody|not/i], ['gamerule keepInventory true', /keepInventory/],
            ['gamerule keepInventory false', /keepInventory/], ['difficulty hard', /hard/i], ['difficulty normal', /normal/i],
            ['give Alice diamond_sword', /Alice/], ['enchant Alice 16 1', /[Ee]nchant|sharpness/], ['effect Alice 1 5 1', /Alice/], ['spawnpoint Alice 30 4 28', /Alice/],
            ['weather rain', /./], ['weather clear', /./], ['time add 10', /time/i], ['tellraw Alice {"text":"psst"}'],
            ['playsound random.pop Alice', /./], ['spreadplayers 30 30 2 5 false Alice', /./], ['setworldspawn 0 4 0', /./],
            ['achievement give achievement.openInventory Alice', /./], ['xp 5 Alice', /Alice/], ['seed', /Seed|\d/],
            ['defaultgamemode survival', /./], ['say hello', /hello/], ['me waves', /waves/], ['list', /Alice/], ['kill Alice', /Alice/]
        ];
        const missing = /^(effect|enchant|xp|defaultgamemode) /;
        for(const [line, answer] of lines.filter(([line]) => !isEarly(version) || !missing.test(line))) {
            const got = await server.command(line, answer);
            check(!/Unknown command|Usage|Something went wrong/i.test(got ?? ''), `${line}: ${got}`);
        }

        await alice.next('position', () => client.write('client_command', RESPAWN));
        const heard = alice.log.some(([name, data]) => name === 'chat' && data.message.includes('psst'));
        check(heard, 'tellraw arrives');
        check(four || alice.last('scoreboard_objective') && alice.last('scoreboard_team'), 'the scoreboard shows');
    }]
];

async function ride(kind, z, summon, forward) {
    const vehicle = await object(kind, summon);
    const seated = ({ entityId, vehicleId }) => entityId === alice.id && vehicleId === vehicle.entityId;
    await alice.next('attach_entity', () => alice.touch(vehicle.entityId), seated);
    const moved = data => data.entityId === vehicle.entityId && (data.dZ > 0 || data.z / 32 > z + 0.6);
    const names = ['rel_entity_move', 'entity_move_look', 'entity_teleport'];
    const from = alice.log.length;
    for(let idx = 0; idx < forward; idx++) {
        client.write('look', { yaw: 0, pitch: 0, onGround: false });
        alice.steer(0.98);
        await sleep(50);
    }

    check(alice.log.slice(from).some(([name, data]) => names.includes(name) && moved(data)), 'it moves');
    const left = ({ entityId, vehicleId }) => entityId === alice.id && vehicleId === -1;
    await alice.next('attach_entity', () => alice.steer(0, true), left);
}

const living = [
    ['rides a boat', async () => {
        place(...row(-4, 4, x => row(2, 12, z => `setblock ${x} 3 ${z} water`).join('\n')));
        await stand(server, alice, 0.5, 4, 0.5);
        await sleep(400);
        await hold(server, alice, 'boat', stack(333));
        await ride(1, 3, () => {
            client.write('position_look', { x: 0.5, stance: 4, y: 5.62, z: 0.5, yaw: 0, pitch: 45, onGround: true });
            alice.use(-1, 255, -1, -1, stack(333));
        }, 25);
    }],
    ['rides a minecart on powered rails', async () => {
        place(...row(2, 10, z => `setblock 10 3 ${z} redstone_block\nsetblock 10 4 ${z} golden_rail`));
        await stand(server, alice, 10.5, 4, 0.5);
        await hold(server, alice, 'minecart', stack(328));
        await ride(10, 2, () => alice.use(10, 4, 2, 1, stack(328)), 25);
    }],
    ['chest, hopper and tnt carts do their job', async () => {
        await stand(server, alice, 16.5, 4, 0.5);
        await server.command('setblock 16 4 2 rail');
        const cart = await object(four ? 11 : 10, () => server.command('summon MinecartChest 16.5 4.1 2.5'));
        check(four || cart.objectData.intField === 1, 'a chest cart');
        const window = await alice.next('open_window', () => alice.touch(cart.entityId));
        check(window.slotCount === 27, `${window.slotCount} slots`);
        alice.close();
        if(four) {
            return;
        }

        await server.command('setblock 40 4 5 activator_rail');
        await server.command('setblock 40 3 5 redstone_block');
        await stand(server, alice, 36.5, 4, 20.5);
        await alice.next('explosion', () => server.command('summon MinecartTNT 40.5 4.1 5.5'), () => true, 9000);
    }],
    ['breeds cows', async () => {
        await stand(server, alice, 20.5, 4, 0.5);
        await hold(server, alice, 'wheat 2', stack(296));
        const cows = [await mob(92, () => server.command('summon Cow 20.5 4 2.5')),
            await mob(92, () => server.command('summon Cow 21.5 4 2.5'))];
        const calf = mob(92, () => cows.forEach(cow => alice.touch(cow.entityId)), 15000);
        check((await calf).entityId > 0, 'a calf');
    }],
    ['tames a wolf and saddles a horse', async () => {
        await stand(server, alice, 26.5, 4, 0.5);
        await hold(server, alice, 'bone 64', stack(352));
        place('setblock 25 4 2 fence', 'setblock 27 4 2 fence', 'setblock 26 4 1 fence', 'setblock 26 4 3 fence');
        const wolf = await mob(95, () => server.command('summon Wolf 26.5 4 2.5'));
        const tame = ({ entityId, metadata }) => {
            return entityId === wolf.entityId && metadata.some(({ key, value }) => key === 16 && (value & 4) !== 0);
        };
        const tamed = alice.next('entity_metadata', () => {}, tame, 15000);
        for(let idx = 0; idx < 30 && !alice.log.some(([name, data]) => name === 'entity_metadata' && tame(data)); idx++) {
            alice.touch(wolf.entityId);
            await sleep(150);
        }

        await tamed;
        await server.command('clear Alice');
        if(isFive(version)) {
            await server.command('summon EntityHorse 28.5 4 0.5', /not a mob|no /i);
            return;
        }

        const horse = await mob(100, () => server.command('summon EntityHorse 28.5 4 0.5 {Tame:1b,Type:0}'));
        await alice.next('attach_entity', () => alice.touch(horse.entityId), ({ vehicleId }) => vehicleId === horse.entityId);
        const window = await alice.next('open_window', () => {
            client.write('entity_action', { entityId: alice.id, actionId: 7, jumpBoost: 0 });
        });
        check(window.inventoryType === 11, `window ${window.inventoryType}`);
        alice.close();
        alice.steer(0, true);
    }],
    ['builds an iron golem', async () => {
        await server.command('gamemode 1 Alice');
        await stand(server, alice, 50.5, 4, 20.5);
        place('setblock 50 4 23 iron_block', 'setblock 50 5 23 iron_block');
        place('setblock 49 5 23 iron_block', 'setblock 51 5 23 iron_block');
        await hold(server, alice, 'pumpkin', stack(86));
        const from = alice.log.length;
        const build = () => alice.use(50, 5, 23, 1, stack(86));
        if(!oldest) {
            return mob(99, build);
        }

        build();
        await sleep(1000);
        const came = alice.log.slice(from).some(([name]) => name === 'spawn_entity_living');
        check(await is(50, 6, 23, 'pumpkin') && !came, 'something came to life');
    }],
    ['fights a wither', async () => {
        await server.command('gamemode 1 Alice');
        await stand(server, alice, 60.5, 4, 40.5);
        place('setblock 60 4 44 soul_sand', ...row(59, 61, x => `setblock ${x} 5 44 soul_sand`));
        await hold(server, alice, 'skull 3 1', stack(397));
        const heads = async () => {
            for(const x of [59, 60, 61]) {
                alice.use(x, 5, 44, 1, stack(397, 1, 1));
                await sleep(150);
            }
        };
        await mob(64, heads);
        await server.command('summon Pig 60.5 4 34.5');
        await object(66, () => {}, 35000);
    }],
    ['meets the dragon in the end', async () => {
        const { x, y, z } = alice.pos;
        const there = await alice.next('respawn', () => {
            return server.command(`setblock ${[x, y, z].map(Math.floor).join(' ')} end_portal`);
        });
        check(there.dimension === 1, `dimension ${there.dimension}`);
        await server.command('tp Alice 0 90 0');
        const seen = alice.log.findLast(([name, data]) => name === 'spawn_entity_living' && data.type === 63);
        const dragon = seen?.[1] ?? await mob(63, () => {}, 12000);
        await server.command('gamemode 1 Alice');
        check(dragon.entityId > 0, 'a dragon');
    }]
];

const NOT_IN_BETA = ['brews a speed potion', 'breeds cows', 'meets the dragon in the end'];
const NOT_IN_1_4 = ['rides a minecart on powered rails'];
const NOT_IN_1_3 = ['tames a wolf and saddles a horse'];
const NOT_IN_1_2 = ['sleeps through the night and wakes up at the bed'];
const NOT_IN_1_1 = ['a hopper feeds a chest and a dispenser shoots'];
const NOT_IN_1_6 = ['pushes and pulls with pistons', 'a piston moves twelve blocks, not thirteen'];
const unknown = [...isThree(version) ? ['fights a wither'] : [], ...isTwo(version) ? ['a tripwire powers its hooks'] : [], ...isBeta(version) ? NOT_IN_BETA : [], ...isSixth(version) ? NOT_IN_1_6 : [], ...fourth ? NOT_IN_1_4 : [], ...isOldest(version) ? NOT_IN_1_3 : [], ...isSecond(version) ? NOT_IN_1_2 : [], ...isFirst(version) ? NOT_IN_1_1 : []];
const scenarios = [play, living][part % 2].filter(([name]) => !unknown.includes(name));
const failed = await run(`old play ${version}`, scenarios);
const broken = alice.log.filter(([name]) => name === 'error' || name === 'kick_disconnect');
check(broken.length === 0, JSON.stringify(broken));
alice.leave();
await sleep(200);
const code = await server.stop();
process.exit(failed || code ? 1 : 0);
