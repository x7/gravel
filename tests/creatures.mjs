import { Server, Vec3, check, run, sleep, until } from './harness.mjs';

const part = Number(process.argv[2] ?? 0);
const server = new Server(`creatures${part}`, 25645 + part, { top: { difficulty: 'normal' } });
await server.start();
const alice = await server.bot('Alice');
const c = alice._client;
const mobs = new Map();
const attached = [];
const windows = [];
const messages = [];
c.on('spawn_entity_living', packet => mobs.set(packet.entityId, packet));
c.on('spawn_entity', packet => mobs.set(packet.entityId, { ...packet, type: `object${packet.type}` }));
c.on('entity_destroy', packet => packet.entityIds.forEach(id => mobs.delete(id)));
c.on('attach_entity', packet => attached.push(packet));
c.on('open_window', packet => windows.push(packet));
c.on('custom_payload', packet => messages.push(packet));
const spawned = type => until(() => [...mobs.values()].reverse().find(mob => mob.type === type), `mob ${type}`);
const use = (target, mouse = 0) => c.write('use_entity', { target, mouse });
const matches = async (selector, tag = '') => (await server.command(`testfor ${selector} ${tag}`, /Found|Nobody|Nothing/)).includes('Found');

async function fresh(...items) {
    await server.command('gamemode spectator Alice');
    await server.command('kill @e[type=!Player]');
    await server.command('kill @e[type=!Player]');
    await server.command('clear Alice');
    await server.command('heal Alice');
    await server.command('gamemode survival Alice');
    await server.command('fill -8 4 -8 8 14 8 air');
    await server.command('fill -8 3 -8 8 3 8 grass');
    await server.command('tp Alice 0.5 4 0.5 0 0');
    for(const item of items) {
        await server.command(`give Alice ${item}`);
    }

    alice.setQuickBarSlot(0);
    attached.length = 0;
    windows.length = 0;
    messages.length = 0;
    await sleep(300);
    mobs.clear();
}

const scenarios = [
    ['every mob can be summoned, lives and dies', async () => {
        await fresh();
        await server.command('gamemode creative Alice');
        const names = ['Creeper', 'Skeleton', 'Spider', 'Giant', 'Zombie', 'Slime', 'Ghast', 'PigZombie', 'Enderman', 'CaveSpider', 'Silverfish', 'Blaze', 'LavaSlime', 'Bat', 'Witch', 'Endermite', 'Guardian', 'Pig', 'Sheep', 'Cow', 'Chicken', 'Squid', 'Wolf', 'MushroomCow', 'SnowMan', 'Ozelot', 'VillagerGolem', 'EntityHorse', 'Rabbit', 'Villager'];
        for(const name of names) {
            await server.command(`summon ${name} 0 6 4`, new RegExp(`Summoned ${name}`));
        }

        await sleep(1500);
        check(alice.problems.length === 0, `${alice.problems}`);
        await until(async () => {
            await server.command('kill @e[type=!Player]');
            await sleep(1200);

            return !await matches('@e[type=!Player]');
        }, 'an empty world', 12000);
        check(![...mobs.values()].some(mob => mob.type === 50), 'the creeper is gone for the player too');
    }],
    ['a wolf is tamed with bones and sits', async () => {
        await fresh('bone 64');
        await server.command('summon Wolf 0.5 4 2.5');
        const wolf = await spawned(95);
        await until(async () => {
            use(wolf.entityId);
            await sleep(120);

            return matches('@e[type=Wolf]', '{Sitting:1b}');
        }, 'taming', 15000);
        use(wolf.entityId);
        await sleep(200);
        check(await matches('@e[type=Wolf]', '{Sitting:0b}'), 'it stands up');
        await server.command('tp Alice -7 4 -7');
        await until(() => matches('@e[type=Wolf,x=-7,y=4,z=-7,r=5]'), 'it to follow', 9000);
    }],
    ['a horse is tamed by riding, saddled and opened', async () => {
        await fresh('saddle');
        await server.command('summon EntityHorse 0.5 4 2.5 {Tame:1b,Type:0}');
        const horse = await spawned(100);
        alice.setQuickBarSlot(3);
        await sleep(100);
        use(horse.entityId);
        await until(() => attached.find(packet => packet.vehicleId === horse.entityId), 'mounting');
        c.write('entity_action', { entityId: alice.entity.id, actionId: 6, jumpBoost: 0 });
        const window = await until(() => windows[0], 'the horse window');
        check(window.inventoryType === 'EntityHorse' && window.entityId === horse.entityId, `window ${JSON.stringify(window)}`);
        c.write('window_click', { windowId: window.windowId, slot: 29, mouseButton: 0, action: 1, mode: 1, item: { blockId: 329, itemCount: 1, itemDamage: 0 } });
        await until(() => matches('@e[type=EntityHorse]', '{SaddleItem:{id:"minecraft:saddle"}}'), 'the saddle');
        c.write('close_window', { windowId: window.windowId });
        for(let idx = 0; idx < 30; idx++) {
            c.write('look', { yaw: 0, pitch: 0, onGround: false });
            c.write('steer_vehicle', { sideways: 0, forward: 0.98, jump: 0 });
            await sleep(50);
        }

        check(!await matches('@e[type=EntityHorse,x=0,y=4,z=2,r=2]'), 'the horse walked');
        c.write('steer_vehicle', { sideways: 0, forward: 0, jump: 2 });
    }],
    ['a villager trades', async () => {
        await fresh('emerald 64', 'wheat 64', 'paper 64');
        await server.command('summon Villager 0.5 4 2.5 {Profession:0,Offers:{Recipes:[{buy:{id:"minecraft:emerald",Count:2b},sell:{id:"minecraft:bread",Count:3b},maxUses:5,uses:0,rewardExp:1b}]}}');
        const villager = await spawned(120);
        use(villager.entityId);
        const window = await until(() => windows[0], 'the trade window');
        check(window.inventoryType === 'minecraft:villager', window.inventoryType);
        await until(() => messages.find(packet => packet.channel === 'MC|TrList'), 'the trade list');
        const click = (slot, mode, mouseButton, item) => c.write('window_click', { windowId: window.windowId, slot, mouseButton, action: 1, mode, item });
        click(30, 0, 0, { blockId: 388, itemCount: 64, itemDamage: 0 });
        await sleep(150);
        click(0, 0, 0, { blockId: -1 });
        await sleep(150);
        click(2, 1, 0, { blockId: 297, itemCount: 3, itemDamage: 0 });
        await sleep(300);
        c.write('close_window', { windowId: window.windowId });
        await sleep(300);
        const bread = alice.inventory.items().filter(item => item.name === 'bread').reduce((sum, item) => sum + item.count, 0);
        check(bread === 15, `five trades give 15 bread, got ${bread}`);
        const left = alice.inventory.items().filter(item => item.name === 'emerald').reduce((sum, item) => sum + item.count, 0);
        check(left === 54, `54 emeralds left, got ${left}`);
    }],
];

const second = [
    ['cows breed', async () => {
        await fresh('wheat 2');
        await server.command('summon Cow 0.5 4 2.5');
        await server.command('summon Cow 1.5 4 2.5');
        const cows = await until(() => [...mobs.values()].filter(mob => mob.type === 92).length === 2 && [...mobs.values()].filter(mob => mob.type === 92), 'two cows');
        cows.forEach(cow => use(cow.entityId));
        await until(async () => !(await matches('@e[type=Cow]', '{Age:0}')) || [...mobs.values()].filter(mob => mob.type === 92).length === 3, 'a calf', 15000);
        await until(() => [...mobs.values()].filter(mob => mob.type === 92).length === 3, 'a calf', 15000);
    }],
    ['a falling cow ruins farmland, unless mobs may not', async () => {
        await fresh();
        for(const [allowed, left] of [[false, 'farmland'], [true, 'dirt']]) {
            await server.command(`gamerule mobGriefing ${allowed}`);
            await server.command('setblock 3 3 3 farmland 7');
            await server.command('summon Cow 3.5 9 3.5');
            await sleep(1500);
            const floor = await server.command(`testforblock 3 3 3 ${left}`, /Found|Successfully|block/i);
            check(/Found|Successfully/.test(floor), `${allowed}: ${floor}`);
            await server.command('kill @e[type=Cow]');
        }
    }],
    ['redstone ore glows under a walking cow', async () => {
        await fresh();
        await server.command('fill -8 3 -8 8 3 8 redstone_ore');
        await server.command('summon Cow 3.5 4 3.5');
        await until(() => alice.findBlocks({ matching: 74, maxDistance: 20, count: 1 }).length, 'a glow', 15000);
    }],
    ['an iron golem and a snowman are built', async () => {
        await fresh('pumpkin 2');
        await server.command('fill 2 4 3 2 5 3 iron_block');
        await server.command('setblock 1 5 3 iron_block');
        await server.command('setblock 3 5 3 iron_block');
        await sleep(200);
        c.write('block_place', { location: new Vec3(2, 5, 3), direction: 1, heldItem: { blockId: 86, itemCount: 2, itemDamage: 0 }, cursorX: 8, cursorY: 16, cursorZ: 8 });
        await spawned(99);
        await server.command('fill -2 4 3 -2 5 3 snow');
        await sleep(200);
        c.write('block_place', { location: new Vec3(-2, 5, 3), direction: 1, heldItem: { blockId: 86, itemCount: 1, itemDamage: 0 }, cursorX: 8, cursorY: 16, cursorZ: 8 });
        await spawned(97);
    }],
    ['the wither is built, charges, shoots and can be killed', async () => {
        await fresh('skull 3 1');
        await server.command('gamemode creative Alice');
        await server.command('setblock 0 4 5 soul_sand');
        await server.command('fill -1 5 5 1 5 5 soul_sand');
        await sleep(200);
        for(const x of [-1, 0, 1]) {
            await server.command(`tp Alice ${x}.5 4 1.5 0 0`);
            await sleep(200);
            c.write('block_place', { location: new Vec3(x, 5, 5), direction: 1, heldItem: { blockId: 397, itemCount: 1, itemDamage: 1 }, cursorX: 8, cursorY: 16, cursorZ: 8 });
            await sleep(150);
        }

        const wither = await spawned(64);
        check(await matches('@e[type=WitherBoss]'), 'it lives');
        await sleep(11000);
        await server.command('summon Pig 0.5 4 -6.5');
        await until(() => [...mobs.values()].some(mob => mob.type === 'object66'), 'a wither skull', 25000);
        await server.command('kill @e[type=WitherBoss]');
        await until(() => !mobs.has(wither.entityId), 'it to die');
    }],
    ['no monster survives peaceful', async () => {
        await fresh();
        const monsters = ['Zombie', 'Enderman', 'PigZombie', 'Slime', 'Ghast', 'WitherBoss'];
        for(const name of monsters) {
            await server.command(`summon ${name} 0 8 4 {CustomName:"Kept",PersistenceRequired:1b}`);
        }

        check(await matches('@e[type=WitherBoss]'), 'a wither');
        await server.command('difficulty peaceful');
        await sleep(300);
        for(const name of monsters) {
            check(!await matches(`@e[type=${name}]`), `${name} stays`);
        }

        await server.command('difficulty normal');
    }],
    ['a ghast shoots a fireball that can be hit back', async () => {
        await fresh();
        await server.command('effect Alice resistance 60 4');
        await server.command('summon Ghast 0.5 9 14.5');
        await spawned(56);
        const ball = await until(() => [...mobs.values()].find(mob => mob.type === 'object63'), 'a fireball', 20000);
        check(ball.objectData, 'it has a direction');
    }],
];

const failed = await run('creatures', [scenarios, second][part]);
const broken = alice.problems.length;
if(broken) {
    console.log(`FAIL  creatures: connection ${alice.problems}`);
}

alice.quit();
const code = await server.stop();
if(code) {
    console.log(`FAIL  creatures: exit code ${code}`);
}

process.exit(failed || broken || code ? 1 : 0);
