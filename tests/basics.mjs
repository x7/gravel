import { Server, Vec3, check, near, run, sleep, until } from './harness.mjs';

const part = Number(process.argv[2] ?? -1);
const server = new Server(`basics${part}`, 25611 + part);
await server.start();
const alice = await server.bot('Alice');
let bob;

const holding = (bot, id) => bot.heldItem?.type === id;
const count = (bot, id) => bot.inventory.items().filter(item => item.type === id).reduce((sum, item) => sum + item.count, 0);
const ground = 4;

async function hold(bot, id, amount = 1, damage = 0) {
    await server.command(`clear ${bot.username}`);
    await server.command(`give ${bot.username} ${id} ${amount} ${damage}`);
    bot.setQuickBarSlot(0);
    await until(() => holding(bot, id), `holding ${id}`);
}

async function put(bot, x, y, z, face = new Vec3(0, 1, 0)) {
    await bot.placeBlock(bot.blockAt(new Vec3(x, y, z)), face);
}

const scenarios = [
    ['joins on the ground', async () => {
        await sleep(500);
        near(alice.entity.position.y, ground, 0.01, 'height');
        check(alice.blockAt(alice.entity.position.offset(0, -1, 0)).name === 'grass', 'stands on grass');
    }],
    ['a second player shows up', async () => {
        bob = await server.bot('Bob');
        await server.command('tp Alice 0.5 4 0.5');
        await server.command('tp Bob 0.5 4 0.5');
        await until(() => alice.players.Bob?.entity, 'Alice sees Bob');
        await until(() => bob.players.Alice?.entity, 'Bob sees Alice');
    }],
    ['chat reaches everyone', async () => {
        const heard = new Promise(done => alice.once('chat', (name, message) => done(`${name}:${message}`)));
        bob.chat('hello there');
        const got = await Promise.race([heard, sleep(3000)]);
        check(got === 'Bob:hello there', `heard ${got}`);
    }],
    ['walking moves the others view of you', async () => {
        const before = alice.players.Bob.entity.position.clone();
        await bob.look(0, 0, true);
        bob.setControlState('forward', true);
        await sleep(1000);
        bob.setControlState('forward', false);
        await sleep(300);
        const seen = alice.players.Bob.entity.position;
        check(seen.distanceTo(before) > 3, `moved ${seen.distanceTo(before)}`);
        near(seen.distanceTo(bob.entity.position), 0, 0.1, 'both agree');
    }],
    ['breaking a block by hand drops it', async () => {
        await server.command('setblock 3 4 3 dirt');
        await server.command('tp Alice 2 4 2');
        await sleep(300);
        await alice.dig(alice.blockAt(new Vec3(3, 4, 3)));
        await server.command('tp Alice 3 4 3');
        await until(() => count(alice, 3) === 1, 'picked up dirt');
        check(bob.blockAt(new Vec3(3, 4, 3)).name === 'air', 'Bob sees air');
    }],
    ['stone needs a pickaxe', async () => {
        await server.command('clear Alice');
        await server.command('tp Alice 2 4 2');
        await server.command('setblock 3 4 3 stone');
        await sleep(200);
        await alice.dig(alice.blockAt(new Vec3(3, 4, 3)));
        await sleep(800);
        check(count(alice, 4) === 0, 'no cobblestone by hand');
        await hold(alice, 278);
        await server.command('tp Alice 2 4 2');
        await server.command('setblock 3 4 3 stone');
        await sleep(200);
        await alice.dig(alice.blockAt(new Vec3(3, 4, 3)));
        await server.command('tp Alice 3 4 3');
        await until(() => count(alice, 4) === 1, 'cobblestone with a pickaxe');
    }],
    ['placing blocks uses them up', async () => {
        await hold(alice, 1, 5);
        await put(alice, 4, 3, 4);
        await until(() => bob.blockAt(new Vec3(4, 4, 4)).name === 'stone', 'Bob sees stone');
        await until(() => alice.heldItem.count === 4, 'one less');
    }],
    ['crafting in the inventory and at a table', async () => {
        await hold(alice, 17, 4);
        const planks = alice.recipesFor(5, null, 1, null)[0];
        await alice.craft(planks, 2, null);
        await until(() => count(alice, 5) === 8, 'eight planks');
        const table = alice.recipesFor(58, null, 1, null)[0];
        await alice.craft(table, 1, null);
        await until(() => count(alice, 58) === 1, 'a table');
        await server.command('setblock 1 4 3 crafting_table');
        await server.command('give Alice 280 2');
        await sleep(200);
        const block = alice.blockAt(new Vec3(1, 4, 3));
        const sword = alice.recipesFor(268, null, 1, block)[0];
        await alice.craft(sword, 1, block);
        await until(() => count(alice, 268) === 1, 'a wooden sword');
    }],
    ['chests keep items for everyone', async () => {
        await server.command('setblock 0 4 4 chest');
        await hold(alice, 264, 10);
        const chest = await alice.openContainer(alice.blockAt(new Vec3(0, 4, 4)));
        await chest.deposit(264, null, 7);
        chest.close();
        await sleep(200);
        await server.command('tp Bob 1 4 2');
        await sleep(300);
        const again = await bob.openContainer(bob.blockAt(new Vec3(0, 4, 4)));
        check(again.containerItems()[0]?.count === 7, `Bob sees ${JSON.stringify(again.containerItems())}`);
        await again.withdraw(264, null, 7);
        again.close();
        check(count(bob, 264) === 7, 'Bob took them');
    }],
    ['furnaces smelt', async () => {
        await server.command('setblock 0 4 0 furnace');
        await server.command('tp Alice 1 4 1');
        await hold(alice, 15, 1);
        await server.command('give Alice 263 1');
        await sleep(200);
        const furnace = await alice.openFurnace(alice.blockAt(new Vec3(0, 4, 0)));
        await furnace.putInput(15, null, 1);
        await furnace.putFuel(263, null, 1);
        await until(() => furnace.outputItem()?.type === 265, 'an iron ingot', 14000);
        await furnace.takeOutput();
        furnace.close();
        await until(() => count(alice, 265) === 1, 'took the ingot');
    }],
    ['dropped items can be picked up by others', async () => {
        await server.command('clear Bob');
        await server.command('tp Bob 8 4 8');
        await server.command('tp Alice 6 4 8');
        await hold(alice, 266, 3);
        await alice.lookAt(new Vec3(8.5, 5, 8.5), true);
        await alice.tossStack(alice.heldItem);
        await sleep(1500);
        const gold = Object.values(alice.entities).find(entity => entity.name === 'Item');
        if(gold) {
            await server.command(`tp Bob ${gold.position.x} 4 ${gold.position.z}`);
        }

        await until(() => count(bob, 266) === 3, 'Bob gets the gold');
    }],
    ['eating fills the food bar', async () => {
        await server.command('gamerule naturalRegeneration false');
        await server.command('effect Alice hunger 5 100');
        await until(() => alice.food < 14, 'getting hungry', 8000);
        await server.command('effect Alice clear');
        const before = alice.food;
        await hold(alice, 364, 2);
        await alice.consume();
        await until(() => alice.food === Math.min(20, before + 8), 'eight points');
    }],
    ['a punched cake is eaten', async () => {
        await server.command('tp Alice 8.5 4 8.5');
        await server.command('effect Alice hunger 5 100');
        await until(() => alice.food < 18, 'getting hungry', 8000);
        await server.command('effect Alice clear');
        await server.command('setblock 8 4 10 cake');
        const location = { x: 8, y: 4, z: 10 };
        alice._client.write('block_dig', { status: 0, location, face: 1 });
        alice._client.write('block_dig', { status: 1, location, face: 1 });
        await until(() => alice.blockAt(new Vec3(8, 4, 10)).metadata === 1, 'the first slice');
        await server.command('setblock 8 4 10 air');
    }],
    ['falling hurts by distance', async () => {
        await server.command('heal Alice');
        await server.command('tp Alice 10.5 14 10.5');
        await until(() => alice.health < 20, 'fall damage');
        near(alice.health, 13, 0.01, 'ten blocks cost seven');
    }],
    ['dying and respawning works', async () => {
        await hold(alice, 57, 2);
        await server.command('kill Alice');
        await until(() => alice.health > 0 && alice.entity.position.distanceTo(new Vec3(0.5, 4, 0.5)) < 12, 'back alive');
        await until(() => count(alice, 57) === 0, 'items are gone');
        check(server.lines.some(line => line.includes('Alice died')), 'death message');
    }],
    ['signs can be written', async () => {
        await server.command('tp Alice 2 4 2');
        await hold(alice, 323, 1);
        await alice.placeBlock(alice.blockAt(new Vec3(3, 3, 2)), new Vec3(0, 1, 0)).catch(() => {});
        await until(() => alice.blockAt(new Vec3(3, 4, 2)).name === 'standing_sign', 'a sign');
        alice.updateSign(alice.blockAt(new Vec3(3, 4, 2)), 'one\ntwo\n\nfour');
        await until(() => /one/.test(bob.blockAt(new Vec3(3, 4, 2)).signText ?? ''), 'Bob reads it');
    }],
    ['doors open and need support', async () => {
        await server.command('tp Alice 2 4 2');
        await hold(alice, 324, 1);
        await alice.lookAt(new Vec3(2.5, 4, 5.5), true);
        await put(alice, 2, 3, 4);
        await until(() => alice.blockAt(new Vec3(2, 5, 4)).name === 'wooden_door', 'upper half');
        await alice.activateBlock(alice.blockAt(new Vec3(2, 4, 4)));
        await until(() => bob.blockAt(new Vec3(2, 4, 4)).metadata & 4, 'open');
        await server.command('setblock 2 3 4 air');
        await until(() => alice.blockAt(new Vec3(2, 4, 4)).name === 'air', 'door fell');
        await server.command('setblock 2 3 4 grass');
    }],
    ['redstone switches a lamp', async () => {
        await server.command('setblock 12 4 12 lever 5');
        await server.command('setblock 13 4 12 redstone_wire');
        await server.command('setblock 14 4 12 redstone_wire');
        await server.command('setblock 15 4 12 redstone_lamp');
        await server.command('tp Alice 12 4 10');
        await sleep(300);
        await alice.activateBlock(alice.blockAt(new Vec3(12, 4, 12)));
        await until(() => alice.blockAt(new Vec3(15, 4, 12)).name === 'lit_redstone_lamp', 'lamp on');
        near(alice.blockAt(new Vec3(14, 4, 12)).metadata, 14, 0, 'wire strength');
        await alice.activateBlock(alice.blockAt(new Vec3(12, 4, 12)));
        await until(() => alice.blockAt(new Vec3(15, 4, 12)).name === 'redstone_lamp', 'lamp off');
    }],
    ['water flows seven blocks and dries up', async () => {
        await server.command('setblock -10 4 -10 water');
        await server.command('tp Alice -8 4 -12');
        await server.command('setblock -10 4 -10 flowing_water');
        await until(() => alice.blockAt(new Vec3(-10, 4, -3)).metadata === 7, 'reaches seven', 9000);
        check(alice.blockAt(new Vec3(-10, 4, -2)).name === 'air', 'not eight');
        await server.command('setblock -10 4 -10 air');
        await until(() => alice.blockAt(new Vec3(-10, 4, -4)).name === 'air', 'dries up', 12000);
    }],
    ['sand falls', async () => {
        await server.command('setblock -4 10 -4 sand');
        await until(() => alice.blockAt(new Vec3(-4, 4, -4)).name === 'sand', 'landed');
    }],
    ['tnt makes a hole', async () => {
        await server.command('fill 40 4 40 42 6 42 dirt');
        await server.command('tp Alice 34 4 34');
        await sleep(500);
        await server.command('setblock 41 7 41 tnt');
        await server.command('setblock 41 8 41 redstone_block');
        await until(() => alice.blockAt(new Vec3(41, 6, 41))?.name === 'air', 'crater', 9000);
    }],
    ['mobs spawn and die', async () => {
        await server.command('tp Alice 34 4 34');
        await server.command('summon Zombie 36.5 4 36.5');
        const zombie = await until(() => Object.values(alice.entities).find(entity => /zombie/i.test(entity.name ?? '')), 'a zombie');
        await hold(alice, 276, 1);
        for(let hit = 0; hit < 8 && alice.entities[zombie.id]; hit++) {
            await alice.lookAt(zombie.position.offset(0, 1, 0), true);
            alice.attack(zombie);
            await sleep(550);
        }

        await until(() => !alice.entities[zombie.id], 'the zombie is dead');
    }],
    ['creative mode places without using items', async () => {
        await server.command('op Alice');
        alice.chat('/gamemode creative');
        await until(() => alice.game.gameMode === 'creative', 'creative');
        await hold(alice, 5, 1);
        const spot = alice.entity.position.floored().offset(2, -1, 0);
        await alice.placeBlock(alice.blockAt(spot), new Vec3(0, 1, 0));
        await sleep(200);
        check(alice.heldItem.count === 1, 'still has it');
        alice.chat('/gamemode survival');
    }],
    ['nobody was kicked', async () => {
        check(!alice.problems.length && !bob.problems.length, [...alice.problems, ...bob.problems].join(', '));
    }]
];
const wanted = scenarios.filter((_, idx) => {
    return part < 0 || idx < 2 || idx === scenarios.length - 1 || idx % 3 === part;
});
const failed = await run('basics', wanted);

const saved = alice.entity.position.clone();
alice.quit();
bob.quit();
await sleep(300);
const code = await server.stop();
console.log(code === 0 ? 'ok    basics: stops cleanly' : `FAIL  basics: exit code ${code}`);
const noise = server.lines.filter(line => /WARN|ERROR|panick|src\//.test(line) && !/Online mode is off/.test(line));
console.log(noise.slice(0, 20).join('\n'));
process.exit(failed || code || !saved ? 1 : 0);
