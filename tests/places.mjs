import { Server, Vec3, check, run, sleep, until } from './harness.mjs';

const server = new Server('places', 25652, {
    top: { gamemode: 'creative', 'view-distance': 5 }, world: { generator: 'normal', seed: '12', monsters: true }
});
await server.start();
const alice = await server.bot('Alice');

async function visit(x, y, z) {
    await server.command('gamemode 3 Alice');
    await server.command(`tp Alice ${x} ${y} ${z}`);
    await until(() => alice.blockAt(new Vec3(x, y, z)), 'the chunk', 15000);
    await alice.waitForChunksToLoad();
}

function count(name) {
    return Object.values(alice.entities).filter(entity => entity.name === name).length;
}

const failed = await run('places', [
    ['a village has houses, farms and villagers', async () => {
        await visit(-376, 90, 344);
        await until(() => count('Villager') >= 5, 'villagers', 8000);
        const seen = id => alice.findBlocks({ matching: id, maxDistance: 60, count: 40 }).length;
        check(seen(60) > 20 && seen(64) > 6 && seen(13) > 20, 'farmland, doors and roads');
    }],
    ['twelve eyes open the stronghold portal', async () => {
        await visit(-38, 30, -710);
        const frames = alice.findBlocks({ matching: 120, maxDistance: 20, count: 20 });
        check(frames.length === 12, `${frames.length} frames`);
        await server.command('gamemode 1 Alice');
        await server.command('give Alice 381 16');
        await server.command('setblock -38 27 -710 stone');
        await server.command('tp Alice -38 28 -710');
        await until(() => alice.inventory.items().length > 0, 'the eyes');
        await alice.equip(alice.inventory.items()[0], 'hand');
        for(const frame of frames) {
            const block = alice.blockAt(frame);
            if(block.metadata < 4) {
                await alice.activateBlock(block);
                await sleep(80);
            }
        }

        await until(() => alice.game.dimension === 'end' || alice.game.dimension === 'the_end', 'the trip', 5000);
        await server.command('gamemode 3 Alice');
        await server.command('tp Alice 0 90 0');
        await until(() => count('EnderDragon') === 1, 'the dragon', 10000);
    }],
    ['a jungle temple has a lever door and two arrow traps', async () => {
        await server.command('kill Alice');
        await sleep(1500);
        await visit(-824, 87, -909);
        const find = matching => alice.findBlocks({ matching, maxDistance: 40, count: 9 });
        const [levers, wires] = [find(69), find(132)];
        check(levers.length === 3 && wires.length === 5, `${levers.length} levers, ${wires.length} wires`);
        check(find(34).length === 0, 'the door starts still');
        await server.command('gamemode 1 Alice');
        await server.command(`tp Alice ${levers[0].x} ${levers[0].y} ${levers[0].z}`);
        for(const lever of levers) {
            await sleep(300);
            await alice.activateBlock(alice.blockAt(lever));
        }

        await until(() => find(34).length > 0, 'the door');
        let arrows = 0;
        alice._client.on('spawn_entity', packet => {
            arrows += packet.type === 60;
        });
        for(const wire of ['-825 86 -901', '-829 86 -906']) {
            arrows = 0;
            await server.command(`tp Alice ${wire}`);
            await until(() => arrows > 0, `an arrow at ${wire}`);
        }
    }],
    ['an ocean monument is guarded', async () => {
        await server.command('kill Alice');
        await sleep(1500);
        await visit(1656, 50, 1160);
        await until(() => count('Guardian') >= 1, 'guardians', 15000);
        check(alice.findBlocks({ matching: 41, maxDistance: 20, count: 9 }).length === 8, 'eight gold blocks');
    }]
]);
alice.quit();
await sleep(200);
const code = await server.stop();
process.exit(failed || code ? 1 : 0);
