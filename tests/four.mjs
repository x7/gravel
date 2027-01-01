import { Server, check, run, sleep } from './harness.mjs';
import { OldBot, at, hold, stack, stand } from './old_bot.mjs';
import { PROTOCOLS, isBeta, isEarly, isFirst, isOne, isSecond, isThree, isTwo } from './old_client.mjs';

const version = process.argv[2] ?? '1.4.7';
const VERSIONS = ['1.4.7', '1.4.5', '1.4.2', '1.3.2', '1.2.5', '1.2.3', '1.1', '1.0', 'b1.8.1', 'b1.7.3', 'b1.6.6', 'b1.5_01', 'b1.4_01', 'b1.3_01', 'b1.2_01', 'b1.1_02', 'b1.0.2'];
const newest = version === '1.4.7';
const three = isThree(version);
const selfish = version === '1.4.2' || three;
const server = new Server(`four ${version}`, 25710 + VERSIONS.indexOf(version), {
    top: { version, gamemode: 'survival', difficulty: 'normal' }
});
server.speaks = version;
await server.start();
const alice = await new OldBot(server, 'Alice').join();
const bob = await new OldBot(server, 'Bob').join();
const BONE_MEAL = stack(351, 1, 15);

const changes = (x, y, z, block, meta) => data => {
    return at(data, x, y, z) && data.type === block && (meta === undefined || data.metadata === meta);
};

async function fertilize(x, y, z, wanted) {
    await hold(server, alice, 'dye 1 15', BONE_MEAL);
    await alice.next('block_change', () => alice.use(x, y, z, 1, BONE_MEAL), wanted);
}

async function dispense(x, item, action) {
    await server.command(`setblock ${x} 4 20 dispenser 3 replace {Items:[{Slot:0b,id:${item},Count:1b,Damage:0}]}`);
    const ret = await action(() => server.command(`setblock ${x + 1} 4 20 redstone_torch 5`));
    await server.command(`setblock ${x + 1} 4 20 air`);
    await server.command(`setblock ${x} 4 20 air`);

    return ret;
}

const spawned = (packet, kind) => press => alice.next(packet, press, data => data.type === kind);
const dropped = id => press => newest
    ? alice.next('entity_metadata', press, ({ metadata }) => metadata.some(({ value }) => value?.blockId === id))
    : alice.next('spawn_item', press, ({ item }) => item.blockId === id);

async function pig(x) {
    const { entityId } = await alice.next('spawn_entity_living', () => server.command(`summon Pig ${x} 4 2.5`), data => data.type === 90);

    return entityId;
}

async function saddle(id, mouse) {
    await hold(server, alice, 'saddle', stack(329));
    await alice.next('set_slot', () => alice.touch(id, mouse), ({ slot, item }) => slot === 36 && item.blockId !== 329);
    await alice.next('attach_entity', () => alice.touch(id), data => data.vehicleId === id);
    alice.touch(id);
}

const scenarios = [
    ['bone meal ripens crops at once', async () => {
        await stand(server, alice, 2.5, 4, 0.5);
        const crops = [[1, 'wheat', 59], [3, 'melon_stem', 105], [2, 'carrots', 141]];
        for(const [x, crop, block] of crops.slice(0, isEarly(version) ? 1 : [3, 2][Number(three)])) {
            await server.command(`setblock ${x} 3 2 farmland 7`);
            await server.command(`setblock ${x} 4 2 ${crop}`);
            await fertilize(x, 4, 2, changes(x, 4, 2, block, 7));
        }
    }],
    ['steps are heard', async () => {
        await stand(server, alice, 60.5, 4, 0.5);
        await stand(server, bob, 62.5, 4, 3.5);
        const from = alice.log.length;
        const step = ({ soundName }) => soundName === 'step.grass';
        await bob.next('named_sound_effect', async () => {
            for(let idx = 0; idx < 25; idx++) {
                alice.move(60.5 + idx * 0.2, 4, 0.5);
                await sleep(50);
            }
        }, step);
        const heard = alice.log.slice(from).some(([name, data]) => name === 'named_sound_effect' && step(data));
        check(heard === selfish, `heard ${heard}`);
    }],
    ['snow does not pile up', async () => {
        await stand(server, alice, 8.5, 4, 0.5);
        await server.command('setblock 8 4 2 snow_layer');
        await hold(server, alice, 'snow_layer', stack(78));
        alice.use(8, 4, 2, 1, stack(78));
        await sleep(300);
        await server.command('testforblock 8 4 2 snow_layer 0', /Found|Successfully|is there/i);
    }],
    ['dispensers know only the old tricks', async () => {
        await stand(server, alice, 14.5, 4, 18.5);
        await dispense(12, 262, spawned('spawn_entity', 60));
        if(!isOne(version)) {
            await dispense(14, 385, spawned('spawn_entity', 64));
        }

        await dispense(16, 46, dropped(46));
        await dispense(18, 306, dropped(306));
    }],
    ['names stay on the item', async () => {
        await stand(server, alice, 20.5, 4, 0.5);
        await server.command('setblock 20 4 2 chest 2 replace {CustomName:"Mine"}');
        await server.command('clear Alice');
        const { windowTitle } = await alice.next('open_window', () => alice.use(20, 4, 2, 1));
        check(windowTitle === (isOne(version) ? 'Chest' : 'container.chest'), windowTitle);
        alice.close();
        await server.command('setblock 21 4 2 chest 2');
        const double = await alice.next('open_window', () => alice.use(20, 4, 2, 1));
        check(double.windowTitle === (isTwo(version) ? 'Large chest' : 'container.chestDouble'), double.windowTitle);
        alice.close();
        await server.command('setblock 21 4 2 air');
    }],
    ['only new versions sneak past a chest', async () => {
        await hold(server, alice, 'stone', stack(1));
        alice.crouch(true);
        await sleep(150);
        const from = alice.log.length;
        alice.use(20, 4, 2, 2, stack(1));
        await sleep(400);
        const opened = alice.log.slice(from).some(([name]) => name === 'open_window');
        check(opened === !newest, `opened ${opened}`);
        alice.crouch(false);
        alice.close();
    }],
    ['only new versions drop a whole stack', async () => {
        await hold(server, alice, 'dirt 20', stack(3));
        const left = () => server.command('clear Alice', /Removed|no items/i);
        alice.dig(3, 0, 0, 0);
        await sleep(200);
        const answer = await left();
        check(/Removed 20 /.test(answer) === !newest, answer);
    }],
    ['efficiency helps the wrong tool', async () => {
        await stand(server, alice, 30.5, 4, 0.5);
        await server.command('clear Alice');
        await server.command('setblock 30 4 2 dirt');
        await alice.next('set_slot', () => server.command('give Alice diamond_pickaxe 1 0 {ench:[{id:32s,lvl:5s}]}'),
            ({ item }) => item.blockId === 278);
        const start = Date.now();
        alice.dig(0, 30, 4, 2);
        await alice.next('block_change', () => alice.dig(2, 30, 4, 2), changes(30, 4, 2, 0));
        const took = Date.now() - start;
        check(took < (newest ? 550 : 330), `${took} ms`);
    }],
    ['armor is not put on by hand', async () => {
        await hold(server, alice, 'iron_helmet', stack(306));
        alice.use(-1, 255, -1, -1, stack(306));
        await sleep(300);
        check(!(alice.slots['0:5']?.blockId > 0), 'no helmet');
    }],
    ['deaths and visits are told the old way', async () => {
        const dies = ({ message }) => /ground/.test(message);
        await sleep(2500);
        await stand(server, bob, 40.5, 4, 0.5);
        await stand(server, bob, 40.5, 34, 0.5);
        const from = alice.log.length;
        for(let y = 33; y >= 4; y--) {
            bob.move(40.5, y, 0.5, y === 4);
        }

        await sleep(600);
        const told = alice.log.slice(from).filter(([name, data]) => name === 'chat' && dies(data)).map(([, { message }]) => message);
        check(told.join() === (isBeta(version) ? '' : 'Bob hit the ground too hard'), told.join());
        const left = await alice.next('chat', () => bob.leave(), ({ message }) => message.includes('left'));
        check(left.message === '§eBob left the game.', left.message);
    }],
    ['babies hatch as babies', async () => {
        await stand(server, alice, 50.5, 4, 0.5);
        const cow = await alice.next('spawn_entity_living', () => server.command('summon Cow 50.5 4 2.5'));
        await hold(server, alice, 'spawn_egg 1 92', stack(383, 1, 92));
        if(version === '1.4.2' || three) {
            const from = alice.log.length;
            alice.touch(cow.entityId);
            await sleep(500);
            return check(!alice.log.slice(from).some(([name]) => name === 'spawn_entity_living'), 'no calf');
        }

        const calf = await alice.next('spawn_entity_living', () => alice.touch(cow.entityId));
        check(calf.metadata.find(({ key }) => key === 12).value === -24000, JSON.stringify(calf.metadata));
    }],
    ['repeaters lock only when they can', async () => {
        await stand(server, alice, 80.5, 4, 3.5);
        await server.command('setblock 82 4 0 redstone_torch 5');
        await server.command('setblock 81 4 0 powered_repeater 3');
        await server.command('setblock 80 4 0 unpowered_repeater 2');
        await server.command('setblock 80 4 -1 redstone_torch 5');
        await sleep(900);
        const state = await server.command('testforblock 80 4 0 powered_repeater 2', /Found|Successfully|is there|not|block/i);
        check(/Found|Successfully|is there/i.test(state) === three, state);
    }],
    ['hitting a pig saddles it', async () => {
        await stand(server, alice, 120.5, 4, 0.5);
        await saddle(await pig(120.5), 1);
    }],
    ['only since 1.4.2 a pig gives its saddle back', async () => {
        await stand(server, alice, 130.5, 4, 0.5);
        const id = await pig(130.5);
        await saddle(id, Number(isFirst(version)));
        await hold(server, alice, 'diamond_sword', stack(276));
        const from = alice.log.length;
        for(let idx = 0; idx < 5; idx++) {
            alice.touch(id, 1);
            await sleep(600);
        }

        const back = alice.log.slice(from).some(([name, data]) => JSON.stringify([name, data.item ?? data.metadata ?? 0]).includes('"blockId":329'));
        check(back === !three, `saddle back ${back}`);
    }],
    ['has nothing newer', async () => {
        const lines = ['give Alice hopper', 'give Alice redstone_block', 'give Alice quartz', 'summon EntityHorse 0 4 0', 'summon MinecartTNT 0 4 0'];
        const older = ['give Alice fireworks', 'give Alice enchanted_book'];
        for(const line of [...lines, ...newest ? [] : older]) {
            await server.command(line, /no item|There is no|unknown|not a mob/i);
        }
    }]
];

const unknown = {
    'steps are heard': isTwo(version), 'babies hatch as babies': PROTOCOLS[version] < 23, 'repeaters lock only when they can': isSecond(version),
    'bone meal ripens crops at once': isFirst(version), 'dispensers know only the old tricks': isFirst(version)
};
const known = scenarios.filter(([name]) => !unknown[name]);
const failed = await run(`four ${version}`, known);
const broken = alice.log.filter(([name]) => name === 'error' || name === 'kick_disconnect');
check(broken.length === 0, JSON.stringify(broken));
alice.leave();
const code = await server.stop();
process.exit(failed || code ? 1 : 0);
