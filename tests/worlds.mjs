import { Server, Vec3, check, near, run, sleep, until } from './harness.mjs';

const server = new Server('worlds', 25618, { world: { generator: 'normal', seed: 'gravel' } });
await server.start();
let alice = await server.bot('Alice');

const count = (bot, id) => bot.inventory.items().filter(item => item.type === id).reduce((sum, item) => sum + item.count, 0);

async function restart() {
    alice.quit();
    await sleep(200);
    check(await server.stop() === 0, 'clean stop');
    server.lines = [];
    await server.start();
    alice = await server.bot('Alice');
}

const failed = await run('worlds', [
    ['spawns on solid ground', async () => {
        await sleep(1000);
        const below = alice.blockAt(alice.entity.position.offset(0, -0.5, 0));
        check(below.boundingBox === 'block', `stands on ${below.name}`);
    }],
    ['the ground has layers and bedrock', async () => {
        const pos = alice.entity.position.floored();
        check(alice.blockAt(new Vec3(pos.x, 0, pos.z)).name === 'bedrock', 'bedrock');
        const names = new Set();
        for(let y = 1; y < 128; y++) {
            for(let x = -20; x < 20; x++) {
                for(let z = -20; z < 20; z += 2) {
                    names.add(alice.blockAt(new Vec3(pos.x + x, y, pos.z + z))?.name);
                }
            }
        }

        for(const name of ['stone', 'dirt', 'coal_ore', 'iron_ore', 'gravel']) {
            check(names.has(name), `has ${name}: ${[...names]}`);
        }
    }],
    ['items, health and builds survive a restart', async () => {
        await server.command('gamerule naturalRegeneration false');
        await server.command('clear Alice');
        await server.command('give Alice 276 1 100');
        await server.command('enchant Alice sharpness 3');
        await server.command('give Alice 1 33 3');
        const pos = alice.entity.position.floored();
        const spot = pos.offset(2, 5, 0);
        await server.command(`setblock ${spot.x} ${spot.y} ${spot.z} chest`);
        await server.command(`setblock ${spot.x} ${spot.y + 1} ${spot.z} wool 14`);
        await sleep(300);
        await restart();
        near(alice.entity.position.distanceTo(pos.offset(0.5, 0, 0.5)), 0, 1.2, 'same place');
        check(count(alice, 1) === 33, 'stone is there');
        const sword = alice.inventory.items().find(item => item.type === 276);
        check(sword?.durabilityUsed === 100 && sword.enchants[0]?.lvl === 3, `sword ${JSON.stringify(sword)}`);
        check(alice.blockAt(spot).name === 'chest', 'chest is there');
        check(alice.blockAt(spot.offset(0, 1, 0)).metadata === 14, 'red wool is there');
    }],
    ['flying across the world loads chunks', async () => {
        await server.command('gamemode creative Alice');
        for(let step = 1; step <= 6; step++) {
            await server.command(`tp Alice ${step * 48} 120 0`);
            await sleep(150);
        }

        await until(() => alice.blockAt(new Vec3(288, 0, 0))?.name === 'bedrock', 'far chunk', 8000);
        await server.command('gamemode survival Alice');
    }],
    ['a nether portal leads to the nether', async () => {
        await server.command('tp Alice 8 150 8');
        await server.command('gamemode creative Alice');
        await server.command('fill 4 149 4 12 149 12 stone');
        await server.command('fill 6 149 8 9 149 8 obsidian');
        await server.command('fill 6 153 8 9 153 8 obsidian');
        await server.command('fill 6 150 8 6 152 8 obsidian');
        await server.command('fill 9 150 8 9 152 8 obsidian');
        await server.command('tp Alice 7 150 6');
        await server.command('clear Alice');
        await server.command('give Alice 259');
        alice.setQuickBarSlot(0);
        await sleep(400);
        const base = alice.blockAt(new Vec3(7, 149, 8));
        alice._client.write('block_place', {
            location: base.position, direction: 1, heldItem: { blockId: 259, itemCount: 1, itemDamage: 0 }, cursorX: 8, cursorY: 16, cursorZ: 8
        });
        await until(() => alice.blockAt(new Vec3(7, 151, 8)).name === 'portal', 'portal lit');
        await server.command('tp Alice 7 150 8');
        await until(() => alice.game.dimension === 'the_nether', 'in the nether', 9000);
        await alice.waitForChunksToLoad();
        await until(() => alice.blockAt(alice.entity.position)?.name === 'portal', 'stands in a portal');
        await sleep(300);
        await server.command('tp Alice ~ ~ ~');
        await server.command('world overworld');
    }],
    ['the end has an island', async () => {
        await server.command('op Alice');
        alice.chat('/world end');
        await until(() => alice.game.dimension === 'the_end', 'in the end', 9000);
        alice.chat('/gamemode creative');
        alice.chat('/tp 0 80 0');
        await sleep(500);
        await alice.waitForChunksToLoad();
        let found = false;
        for(let y = 20; y < 80; y++) {
            found ||= alice.blockAt(new Vec3(0, y, 0))?.name === 'end_stone';
        }

        check(found, 'end stone below');
        alice.chat('/world overworld');
        await until(() => alice.game.dimension === 'overworld', 'back home', 9000);
    }],
    ['night comes', async () => {
        alice.chat('/gamemode survival');
        await server.command('difficulty hard');
        await server.command('time set night');
        await until(() => alice.time.timeOfDay >= 13000, 'night');
    }],
    ['nobody was kicked', async () => {
        check(!alice.problems.length, alice.problems.join(', '));
    }]
]);

alice.quit();
await sleep(200);
const code = await server.stop();
console.log(server.lines.filter(line => /WARN|ERROR|panick/.test(line) && !/Online mode/.test(line)).slice(0, 20).join('\n'));
process.exit(failed || code ? 1 : 0);
