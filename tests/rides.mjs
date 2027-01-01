import { Server, Vec3, check, near, run, sleep, until } from './harness.mjs';

const part = Number(process.argv[2] ?? 0);
const server = new Server(`rides${part}`, 25640 + part);
await server.start();
const alice = await server.bot('Alice');
const objects = new Map();
const attached = [];
const windows = [];
const c = alice._client;
c.on('spawn_entity', packet => objects.set(packet.entityId, packet));
c.on('spawn_entity_painting', packet => objects.set(packet.entityId, { ...packet, type: 'painting' }));
c.on('spawn_entity_living', packet => objects.set(packet.entityId, { ...packet, type: `mob${packet.type}` }));
c.on('entity_destroy', packet => packet.entityIds.forEach(id => objects.delete(id)));
c.on('attach_entity', packet => attached.push(packet));
c.on('open_window', packet => windows.push(packet));
const find = type => [...objects.values()].reverse().find(object => object.type === type);
const spawned = type => until(() => find(type), `object ${type}`);
const use = (target, mouse = 0) => c.write('use_entity', { target, mouse });
const place = (location, direction, cursor = [8, 16, 8]) => c.write('block_place', {
    location, direction, heldItem: { blockId: -1 }, cursorX: cursor[0], cursorY: cursor[1], cursorZ: cursor[2]
});
const steer = (sideways, forward, jump) => c.write('steer_vehicle', { sideways, forward, jump });

async function fresh(...items) {
    await server.command('kill @e[type=!Player]');
    await server.command('clear Alice');
    await server.command('gamemode survival Alice');
    await server.command('fill -8 4 -8 8 12 8 air');
    await server.command('fill -8 3 -8 8 3 8 grass');
    await server.command('tp Alice 0 4 0 0 0');
    for(const item of items) {
        await server.command(`give Alice ${item}`);
    }

    alice.setQuickBarSlot(0);
    attached.length = 0;
    windows.length = 0;
    await sleep(400);
    objects.forEach((object, id) => typeof object.type === 'number' && object.type === 2 && objects.delete(id));
}

const scenarios = [
    ['a boat is placed on water, ridden, steered and left', async () => {
        await fresh('boat');
        await server.command('fill -6 3 2 6 3 8 water');
        await server.command('tp Alice 0 4 0 0 50');
        await sleep(300);
        c.write('block_place', { location: new Vec3(-1, -1, -1), direction: -1, heldItem: { blockId: 333, itemCount: 1, itemDamage: 0 }, cursorX: 0, cursorY: 0, cursorZ: 0 });
        const boat = await spawned(1);
        use(boat.entityId);
        const ride = await until(() => attached.find(packet => packet.vehicleId === boat.entityId), 'mounting');
        check(ride.entityId === alice.entity.id && !ride.leash, 'the rider is attached');
        const before = await server.command('testfor @e[type=Boat]', /Found/);
        check(before, 'boat exists');
        for(let idx = 0; idx < 20; idx++) {
            c.write('look', { yaw: 0, pitch: 0, onGround: false });
            steer(0, 0.98, 0);
            await sleep(50);
        }

        await server.command('testfor @e[type=Boat,x=0,y=3,z=2,r=1]', /Nobody matches/);
        steer(0, 0, 2);
        await until(() => attached.some(packet => packet.vehicleId === -1), 'leaving');
    }],
    ['a minecart rolls along powered rails and carries a rider', async () => {
        await fresh('minecart');
        await server.command('fill 0 3 2 0 3 8 redstone_block');
        await server.command('fill 0 4 2 0 4 8 golden_rail');
        await server.command('setblock 0 4 9 stone');
        await server.command('tp Alice 0.5 4 0.5 0 30');
        await sleep(300);
        place(new Vec3(0, 4, 2), 1);
        const cart = await spawned(10);
        use(cart.entityId);
        await until(() => attached.find(packet => packet.vehicleId === cart.entityId), 'mounting');
        steer(0, 0.98, 0);
        steer(0, 0.98, 0);
        await until(async () => {
            steer(0, 0.98, 0);
            return (await server.command('testfor @e[type=MinecartRideable,x=0,y=4,z=7,r=2]', /Found|Nobody/)).includes('Found');
        }, 'the cart to roll');
        steer(0, 0, 2);
    }],
    ['a chest cart opens, stores and drops its items', async () => {
        await fresh('dirt 5');
        await server.command('setblock 0 4 2 rail');
        await server.command('summon MinecartChest 0.5 4.1 2.5');
        const cart = await spawned(10);
        check(cart.objectData.intField === 1 || cart.objectData === 1, 'it is a chest cart');
        use(cart.entityId);
        const window = await until(() => windows[0], 'the chest window');
        check(window.slotCount === 27, `27 slots, got ${window.slotCount}`);
        c.write('window_click', { windowId: window.windowId, slot: 54, mouseButton: 0, action: 1, mode: 1, item: { blockId: 3, itemCount: 5, itemDamage: 0 } });
        await sleep(200);
        c.write('close_window', { windowId: window.windowId });
        await server.command('testfor @e[type=MinecartChest] {Items:[{id:"minecraft:dirt",Count:5b}]}', /Found/);
        await server.command('kill @e[type=MinecartChest]');
    }],
    ['a hopper cart swallows items and an activator rail lights a tnt cart', async () => {
        await fresh();
        await server.command('setblock 0 4 3 rail');
        await server.command('summon MinecartHopper 0.5 4.1 3.5');
        await server.command('summon Item 0.5 5 3.5 {Item:{id:"minecraft:stone",Count:3b}}');
        await sleep(1500);
        await server.command('testfor @e[type=MinecartHopper] {Items:[{id:"minecraft:stone"}]}', /Found/);
        await server.command('kill @e[type=!Player]');
        await server.command('setblock 5 3 5 redstone_block');
        await server.command('setblock 5 4 5 activator_rail');
        await server.command('summon MinecartTNT 5.5 4.1 5.5');
        await server.command('gamemode creative Alice');
        await until(async () => (await server.command('testfor @e[type=MinecartTNT]', /Found|Nobody/)).includes('Nobody'), 'the explosion', 8000);
    }],
    ['riders and horses feel a fall', async () => {
        await fresh();
        await server.command('gamemode survival Alice');
        await server.command('setblock 0 15 2 stone');
        await server.command('summon EntityHorse 0.5 16 2.5 {HealF:30f,Attributes:[{Name:"generic.maxHealth",Base:30d}]}');
        await sleep(300);
        await server.command('setblock 0 15 2 air');
        await sleep(2000);
        await server.command('testfor @e[type=EntityHorse] {HealF:27f}', /Found/);
        await server.command('kill @e[type=EntityHorse]');
        await server.command('setblock 0 15 2 stone');
        await server.command('summon Pig 0.5 16 2.5 {Saddle:1b}');
        await server.command('tp Alice 0.5 16 1.5');
        const pig = await until(() => Object.values(alice.entities).find(({ name }) => /^pig$/i.test(name)), 'the pig');
        use(pig.id);
        await until(() => attached.find(packet => packet.vehicleId === pig.id), 'mounting');
        await server.command('setblock 0 15 2 air');
        await until(() => alice.health < 20, 'a hurt rider');
        steer(0, 0, 2);
        await server.command('kill @e[type=Pig]');
    }],
    ['a detector rail powers its surroundings', async () => {
        await fresh();
        await server.command('setblock 0 4 3 detector_rail');
        await server.command('setblock 1 4 3 redstone_wire');
        await server.command('summon MinecartRideable 0.5 4.1 3.5');
        await until(() => alice.blockAt(new Vec3(1, 4, 3))?.metadata === 15, 'power');
        await server.command('kill @e[type=MinecartRideable]');
        await until(() => alice.blockAt(new Vec3(1, 4, 3))?.metadata === 0, 'power to go');
    }],
];

const second = [
    ['an item frame takes an item, turns it and drops it', async () => {
        await fresh('item_frame', 'diamond');
        await server.command('setblock 0 5 3 stone');
        await sleep(200);
        place(new Vec3(0, 5, 3), 2, [8, 8, 0]);
        const frame = await spawned(71);
        alice.setQuickBarSlot(1);
        await sleep(100);
        use(frame.entityId);
        await sleep(200);
        await server.command('testfor @e[type=ItemFrame] {Item:{id:"minecraft:diamond"},ItemRotation:0b}', /Found/);
        use(frame.entityId);
        await sleep(200);
        await server.command('testfor @e[type=ItemFrame] {ItemRotation:1b}', /Found/);
        use(frame.entityId, 1);
        await sleep(200);
        await server.command('testfor @e[type=ItemFrame] {Item:{}}', /Nothing/);
        await server.command('setblock 0 5 3 air');
        await until(() => !objects.has(frame.entityId), 'the frame to fall');
    }],
    ['a painting hangs where it fits', async () => {
        await fresh('painting');
        await server.command('fill -3 4 4 3 8 4 stone');
        await sleep(200);
        place(new Vec3(0, 5, 4), 2, [8, 8, 0]);
        const painting = await spawned('painting');
        check(typeof painting.title === 'string' && painting.direction === 2, `title ${painting.title} facing ${painting.direction}`);
        use(painting.entityId, 1);
        await until(() => !objects.has(painting.entityId), 'the painting to break');
    }],
    ['an armor stand wears what it is given', async () => {
        await fresh('armor_stand', 'diamond_helmet');
        place(new Vec3(0, 3, 2), 1);
        const stand = await spawned(78);
        const gear = [];
        c.on('entity_equipment', packet => packet.entityId === stand.entityId && gear.push(packet));
        alice.setQuickBarSlot(1);
        await sleep(100);
        c.write('use_entity', { target: stand.entityId, mouse: 2, x: 0, y: 1.8, z: 0 });
        await until(() => gear.some(packet => packet.slot === 4 && packet.item.blockId === 310), 'the helmet');
        use(stand.entityId, 1);
        await sleep(150);
        use(stand.entityId, 1);
        await until(() => !objects.has(stand.entityId), 'the stand to break');
    }],
    ['a lead ties an animal to a fence', async () => {
        await fresh('lead', 'stick');
        await server.command('setblock 2 4 2 fence');
        await server.command('summon Cow 0.5 4 2.5');
        const cow = await spawned('mob92');
        use(cow.entityId);
        await until(() => attached.find(packet => packet.entityId === cow.entityId && packet.leash && packet.vehicleId === alice.entity.id), 'the lead');
        alice.setQuickBarSlot(1);
        await sleep(100);
        place(new Vec3(2, 4, 2), 2, [8, 8, 0]);
        const knot = await spawned(77);
        await until(() => attached.find(packet => packet.leash && packet.vehicleId === knot.entityId), 'the knot');
        use(knot.entityId);
        await until(() => !objects.has(knot.entityId), 'the knot to go');
    }],
    ['an end crystal blows up when hit', async () => {
        await fresh();
        await server.command('summon EnderCrystal 0.5 4 3.5');
        const crystal = await spawned(51);
        await server.command('gamemode creative Alice');
        use(crystal.entityId, 1);
        await until(() => !objects.has(crystal.entityId), 'the explosion');
        check(alice.blockAt(new Vec3(0, 3, 3)).name === 'air', 'there is a crater');
    }],
    ['a tripwire powers its hooks', async () => {
        await fresh();
        await server.command('setblock -3 5 3 stone');
        await server.command('setblock 4 5 3 stone');
        await server.command('setblock -2 5 3 tripwire_hook 3');
        await server.command('setblock 3 5 3 tripwire_hook 1');
        await server.command('fill -1 5 3 2 5 3 tripwire');
        await until(() => (alice.blockAt(new Vec3(3, 5, 3)).metadata & 4) === 4, 'the hooks to connect');
        await server.command('summon Item 0.5 5.05 3.5 {Item:{id:"minecraft:stone",Count:1b}}');
        await until(() => (alice.blockAt(new Vec3(3, 5, 3)).metadata & 8) === 8, 'the pull');
        await until(() => (alice.blockAt(new Vec3(3, 5, 3)).metadata & 8) === 0, 'the release');
    }],
];

const failed = await run('rides', [scenarios, second][part]);
near(alice.problems.length, 0, 0, `problems ${alice.problems}`);
alice.quit();
await server.stop();
process.exit(failed ? 1 : 0);
