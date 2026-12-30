import { cpSync, existsSync, mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';
import protocol from 'minecraft-protocol';
import { Server, Vec3, check, near, run, sleep, until } from './harness.mjs';

const ROOT = resolve(import.meta.dirname, '..');
const LIBRARIES = join(ROOT, 'run/libraries');
const PROBE = join(ROOT, 'run/probe.jar');

if(!existsSync(PROBE)) {
    console.log('skip  plugins: run tests/plugin/build.sh first');
    process.exit(0);
}

const server = new Server('plugins', 26080);
mkdirSync(join(server.folder, 'plugins'));
cpSync(PROBE, join(server.folder, 'plugins/Probe.jar'));
if(existsSync(LIBRARIES)) {
    cpSync(LIBRARIES, join(server.folder, 'libraries'), { recursive: true });
}

await server.start();

const words = [];
const joins = async (name, options) => {
    const bot = await server.bot(name, options);
    bot.on('message', message => words.push(`${name}: ${message.toString()}`));

    return bot;
};
const hears = (name, text) => until(() => words.some(line => line === `${name}: ${text}`), `${name} to hear "${text}"`);
const refused = async name => {
    const failure = await server.bot(name).then(() => null, error => error.message);
    check(failure, `${name} got in`);

    return failure;
};
const seen = async () => {
    const line = await server.command('probe seen', /seen \{/);
    const parts = line.slice(line.indexOf('{') + 1, line.lastIndexOf('}')).split(', ');

    return new Map(parts.map(part => part.split('=')).map(([name, count]) => [name, Number(count)]));
};
const expect = async (names, what) => {
    let missing = names;
    await until(async () => {
        const known = await seen();
        missing = names.filter(name => !known.has(name));

        return missing.length === 0 || sleep(400);
    }, what, 9000).catch(() => {});
    check(missing.length === 0, `${what}: nothing heard of ${missing.join(', ')}`);
};
const block = (bot, x, y, z) => bot.blockAt(new Vec3(x, y, z));
const count = (bot, id) => bot.inventory.items().filter(item => item.type === id).reduce((sum, item) => sum + item.count, 0);

const alice = await joins('Alice');
const goes = async (x, y, z) => {
    await server.command(`tp Alice ${x} ${y} ${z}`);
    await until(() => alice.entity.position.distanceTo(new Vec3(x, y, z)) < 1.5, 'the trip');
};
const holds = async (item, id, amount = 1) => {
    await server.command('clear Alice');
    await server.command(`give Alice ${item} ${amount}`);
    await until(() => count(alice, id) === amount, `${amount} of ${item}`);
    await alice.equip(alice.inventory.items().find(stack => stack.type === id), 'hand');
};
const without = async (event, action) => {
    await server.command(`probe refuse ${event}`);
    await action();
    await server.command('probe allow');
};

const failed = await run('plugins', [
    ['world checks pass', async () => {
        await server.command('probe check', /probe done, 0 failed/);
    }],
    ['player checks pass', async () => {
        alice.chat('/probe me');
        const done = await until(() => server.lines.filter(line => line.includes('probe done, '))[1], 'the player checks');
        check(done.includes(', 0 failed'), server.lines.filter(line => line.includes('probe FAIL')).join(' | '));
    }],
    ['a plugin turns people away', async () => {
        check((await refused('Early')).includes('too early'), 'early reason');
        check((await refused('Banned')).includes('not you'), 'ban reason');
    }],
    ['a plugin writes the join and quit lines', async () => {
        const bob = await joins('Bob');
        await hears('Alice', 'welcome Bob');
        bob.quit();
        await hears('Alice', 'bye Bob');
    }],
    ['a plugin answers the server list', async () => {
        const answer = await protocol.ping({ host: '127.0.0.1', port: 26080, version: '1.8.9' });
        check(JSON.stringify(answer.description).includes('probed'), 'motd');
        check(answer.players.max === 123, 'most players');
    }],
    ['a plugin rewrites chat', async () => {
        alice.chat('a bad day');
        await hears('Alice', '[Alice] a good day');
    }],
    ['commands follow permissions', async () => {
        await server.command('deop Alice');
        alice.chat('/secret');
        await hears('Alice', 'Not for you');
        check(!words.includes('Alice: the secret'), 'secret leaked');
        await server.command('op Alice');
        alice.chat('/secret');
        await hears('Alice', 'the secret');
    }],
    ['a menu opens and stays untouched', async () => {
        const opened = new Promise(done => alice.once('windowOpen', done));
        alice.chat('/probe menu');
        const menu = await opened;
        await until(() => menu.slots[13]?.type === 264, 'the diamond');
        await alice.clickWindow(13, 0, 0).catch(() => {});
        await hears('Alice', 'picked 13');
        await until(() => alice.currentWindow === null, 'the menu to close');
        check(count(alice, 264) === 0, 'the diamond got out');
    }],
    ['digging and placing can be refused', async () => {
        await server.command('gamemode creative Alice');
        await goes(5.5, 4, 5.5);
        await holds('stone', 1, 5);
        await without('BlockBreakEvent', async () => {
            await alice.dig(block(alice, 6, 3, 6)).catch(() => {});
            await sleep(300);
            check(block(alice, 6, 3, 6).type !== 0, 'it broke');
        });
        await without('BlockPlaceEvent', async () => {
            await alice.placeBlock(block(alice, 7, 3, 5), new Vec3(0, 1, 0)).catch(() => {});
            await sleep(300);
            check(block(alice, 7, 4, 5).type === 0, 'it stands');
        });
        await alice.placeBlock(block(alice, 7, 3, 5), new Vec3(0, 1, 0));
        await until(() => block(alice, 7, 4, 5).type === 1, 'the stone');
        await alice.dig(block(alice, 7, 4, 5));
        await until(() => block(alice, 7, 4, 5).type === 0, 'the hole');
        await expect(['PlayerInteractEvent', 'BlockBreakEvent', 'BlockPlaceEvent', 'BlockCanBuildEvent'], 'digging');
    }],
    ['a plugin colours signs', async () => {
        await holds('sign', 323);
        await alice.placeBlock(block(alice, 3, 3, 5), new Vec3(0, 1, 0));
        await until(() => block(alice, 3, 4, 5).type === 63, 'the sign');
        alice.updateSign(block(alice, 3, 4, 5), 'hello\nyou');
        await until(() => JSON.stringify(block(alice, 3, 4, 5).blockEntity ?? {}).includes('red'), 'red letters');
    }],
    ['dropping and picking up can be refused', async () => {
        await server.command('gamemode survival Alice');
        await holds('dirt', 3, 4);
        await without('PlayerDropItemEvent', async () => {
            await alice.tossStack(alice.heldItem).catch(() => {});
            await sleep(400);
            check(count(alice, 3) === 4, `kept ${count(alice, 3)}`);
        });
        await without('PlayerPickupItemEvent', async () => {
            await server.command('summon Item 5.5 4 5.5 {Item:{id:"stick",Count:3b,Damage:0s}}');
            await sleep(900);
            check(count(alice, 280) === 0, 'picked up');
        });
        await until(() => count(alice, 280) === 3, 'the sticks');
        await expect(['PlayerDropItemEvent', 'PlayerPickupItemEvent', 'ItemSpawnEvent'], 'items');
    }],
    ['damage, food and death go through plugins', async () => {
        await goes(5.5, 4, 5.5);
        await without('EntityDamageEvent', async () => {
            await goes(5.5, 14, 5.5);
            await sleep(1800);
            check(alice.health === 20, `health ${alice.health}`);
        });
        await holds('dirt', 3, 4);
        await server.command('kill Alice');
        await hears('Alice', 'Alice is no more');
        await until(() => alice.entity.position.distanceTo(new Vec3(30.5, 4, 30.5)) < 2, 'the new place');
        check(count(alice, 3) === 4, 'inventory lost');
        await expect(['EntityDamageEvent', 'PlayerDeathEvent', 'PlayerRespawnEvent', 'PlayerTeleportEvent'], 'dying');
    }],
    ['mobs, shots and blasts are announced', async () => {
        await goes(30.5, 4, 30.5);
        await server.command('summon Zombie 34 4 30');
        await holds('bow', 261);
        await server.command('give Alice arrow 5');
        await alice.lookAt(new Vec3(34, 5, 30), true);
        alice.activateItem();
        await sleep(1200);
        alice.deactivateItem();
        await sleep(800);
        await server.command('kill @e[type=Zombie]');
        await server.command('gamemode creative Alice');
        await server.command('summon PrimedTnt 60 4 60 {Fuse:5}');
        await server.command('setblock 62 4 30 stone');
        await sleep(700);
        await expect([
            'CreatureSpawnEvent', 'EntityShootBowEvent', 'ProjectileLaunchEvent', 'ProjectileHitEvent', 'EntityDeathEvent',
            'ExplosionPrimeEvent', 'EntityExplodeEvent', 'EntityTargetLivingEntityEvent'
        ], 'fighting');
    }],
    ['the world announces its changes', async () => {
        await goes(40.5, 4, 40.5);
        await server.command('gamerule randomTickSpeed 400');
        for(const line of [
            'setblock 40 4 45 flowing_water', 'setblock 44 4 40 sand', 'setblock 44 5 40 sand', 'setblock 44 4 40 air',
            'setblock 36 3 36 farmland 7', 'setblock 36 4 36 wheat', 'setblock 37 3 36 farmland 7', 'setblock 37 4 36 wheat', 'setblock 35 3 36 farmland 7', 'setblock 35 4 36 wheat', 'setblock 48 4 40 leaves 8', 'setblock 48 3 36 dirt',
            'setblock 36 4 44 furnace', 'setblock 36 5 44 hopper', 'setblock 34 4 40 netherrack', 'setblock 34 5 40 fire', 'fill 20 3 40 26 3 46 netherrack', 'fill 20 5 40 26 5 46 wool', 'fill 20 4 41 26 4 41 fire', 'fill 20 4 45 26 4 45 fire',
            'setblock 33 5 40 wool', 'setblock 34 5 41 wool', 'setblock 33 6 40 wool', 'setblock 34 6 41 wool', 'setblock 34 6 40 wool', 'setblock 50 4 50 redstone_block', 'setblock 51 4 50 redstone_wire',
            'setblock 52 4 50 piston 1', 'setworldspawn 1 4 1', 'save-all'
        ]) {
            await server.command(line);
        }

        await server.command('blockdata 36 4 44 {Items:[{Slot:0b,id:"sand",Count:2b},{Slot:1b,id:"coal",Count:2b}],CookTime:190s}');
        await server.command('blockdata 36 5 44 {Items:[{Slot:0b,id:"sand",Count:2b}]}');
        await sleep(4000);
        await server.command('gamerule randomTickSpeed 3');
        await expect([
            'BlockFromToEvent', 'EntityChangeBlockEvent', 'BlockGrowEvent', 'LeavesDecayEvent', 'BlockSpreadEvent', 'BlockPhysicsEvent',
            'FurnaceBurnEvent', 'FurnaceSmeltEvent', 'InventoryMoveItemEvent', 'BlockIgniteEvent', 'BlockBurnEvent', 'BlockRedstoneEvent',
            'BlockPistonExtendEvent', 'SpawnChangeEvent', 'WorldSaveEvent', 'ChunkLoadEvent', 'ServerCommandEvent'
        ], 'the world');
    }],
    ['windows, carts and pets are announced', async () => {
        await server.command('weather rain');
        await server.command('weather clear');
        await goes(10.5, 4, 40.5);
        await server.command('setblock 12 4 40 chest');
        await until(() => block(alice, 12, 4, 40).type === 54, 'the chest');
        await without('InventoryOpenEvent', async () => {
            let opened = false;
            const note = () => { opened = true; };
            alice.once('windowOpen', note);
            await alice.activateBlock(block(alice, 12, 4, 40));
            await sleep(400);
            alice.off('windowOpen', note);
            check(!opened, 'it opened');
        });
        const chest = await alice.openChest(block(alice, 12, 4, 40));
        chest.close();
        await server.command('summon MinecartRideable 10.5 4 42.5');
        const cart = await until(() => Object.values(alice.entities).find(entity => entity.name === 'minecart' || entity.displayName === 'Minecart'), 'the cart');
        await alice.activateEntity(cart);
        await until(() => alice.vehicle, 'the seat');
        alice.dismount();
        await sleep(500);
        await expect([
            'WeatherChangeEvent', 'InventoryOpenEvent', 'InventoryCloseEvent', 'InventoryClickEvent', 'VehicleEnterEvent', 'VehicleExitEvent',
            'PlayerInteractEntityEvent', 'PlayerMoveEvent', 'PlayerCommandPreprocessEvent', 'PlayerGameModeChangeEvent'
        ], 'windows');
    }],
    ['commands complete', async () => {
        const words = await alice.tabComplete('/probe ');
        check(words.map(word => typeof word === 'string' ? word : word.match).includes('seen'), JSON.stringify(words));
    }]
]);
console.log(`heard ${[...(await seen()).keys()].join(' ')}`);
alice.quit();
await sleep(200);
const code = await server.stop();
process.exit(failed || code ? 1 : 0);
