// Run from the contract root. Only a new, private OffCKB chain is used.
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const { createHash } = require('node:crypto')
const { spawn } = require('node:child_process')
const { setTimeout: sleep } = require('node:timers/promises')
const ccc = require('@ckb-ccc/core')
const cli = path.dirname(require.resolve('@offckb/cli/package.json'))
const genesis = '0xd4cef48181d67b02e518b4628aa094f6f48396e2b417d78fbe652a2e816bbf3d'
const url = 'http://127.0.0.1:19141'
// Run the same signed workloads on the two releases for cycle comparisons.
const compareShards = process.argv.includes('--compare-shards')
const m = ccc.mol
function metaCodecs(script) {
  const auth = m.option(m.table({ kind: m.Uint8, hash: m.Byte32, script: m.option(script) }))
  const common = {
    flags: m.Uint8,
    decimals: m.Uint8,
    supply: m.Uint128LE,
    cap: m.option(m.Uint128LE),
    admin: auth,
    mint: auth,
    editor: auth,
  }
  const display = { name: m.Bytes, symbol: m.Bytes, uri: m.Bytes, extra: m.Bytes }
  return {
    sudt: m.table({ ...common, ...display }),
    xudt: m.table({
      ...common,
      access: auth,
      extensions: m.vector(m.table({ kind: m.Uint8, script })),
      ...display,
    }),
  }
}
const codecs = metaCodecs(ccc.Script)
const shard = m.table({ range: m.struct({ start: m.Byte32, end: m.Byte32 }), entries: m.Byte32Vec })
const key = (n) => '0x' + n.toString(16).padStart(64, '0')
const max = (1n << 256n) - 1n
const binaries = {}
for (const line of fs.readFileSync('checksums.txt', 'utf8').trim().split(/\r?\n/)) {
  const [sha, file] = line.split(/\s+/)
  const data = fs.readFileSync(file)
  assert.equal(createHash('sha256').update(data).digest('hex'), sha)
  binaries[path.basename(file)] = data
}
binaries.lock = fs.readFileSync(process.env.ALWAYS_SUCCESS)
assert.equal(
  ccc.hashCkb(binaries.lock),
  '0x3b521cc4b552f109d092d8cc468a8048acb53c5952dbe769d2b2f9cf6e47f7f1',
)
async function rpc(method, params = []) {
  const response = await fetch(url, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ id: 1, jsonrpc: '2.0', method, params }),
    signal: AbortSignal.timeout(5000),
  })
  const { result, error } = await response.json()
  if (error) throw Error(JSON.stringify(error))
  return result
}

async function start() {
  assert.equal(require('@offckb/cli/package.json').version, '0.5.1')
  await assert.rejects(
    fetch(url, { signal: AbortSignal.timeout(1500) }),
    (e) => e.cause?.code === 'ECONNREFUSED',
  )
  const dir = fs.mkdtempSync(path.resolve('build', 'offckb-'))
  console.log('Fresh OffCKB directory', dir)
  fs.cpSync(path.join(cli, 'ckb/devnet'), dir, {
    recursive: true,
    filter: (f) => path.basename(f) !== 'data',
  })
  const config = path.join(dir, 'ckb.toml')
  fs.writeFileSync(
    config,
    fs
      .readFileSync(config, 'utf8')
      .replace('modules = ["Net"', 'modules = ["IntegrationTest", "Net"')
      .replace('0.0.0.0/tcp/8115', '127.0.0.1/tcp/19142')
      .replace('127.0.0.1:8114', '127.0.0.1:19141')
      .replace('127.0.0.1:18114', '127.0.0.1:19143'),
  )
  const node = spawn(process.env.CKB_BIN, ['run', '-C', dir], {
    windowsHide: true,
    stdio: ['ignore', 'ignore', 'inherit'],
  })
  try {
    let tip
    for (let i = 0; i < 100 && tip == null; i++) {
      assert.equal(node.exitCode, null)
      await sleep(150)
      tip = await rpc('get_tip_header').catch(() => null)
    }
    assert.equal(tip?.hash, genesis)
    console.log('Genesis', tip.hash)
    for (let i = 0; i < 5; i++) await rpc('generate_block')
    await run()
  } finally {
    node.kill()
  }
}

async function run() {
  const client = new ccc.ClientPublicTestnet({
    url,
    fallbacks: [],
    scripts: {
      [ccc.KnownScript.NervosDao]: {
        codeHash: '0x82d76d1b75fe2fd9a27dfbaa65a039221a380d76c926f378d3f81cf3e7e13f2e',
        hashType: 'type',
        cellDeps: [
          {
            cellDep: {
              depType: 'code',
              outPoint: {
                txHash: '0x5f93600038e2b2e64bff434f0456ec3f7a48cbe59f3c413161c20a765a7cdd7a',
                index: 2,
              },
            },
          },
        ],
      },
      [ccc.KnownScript.AnyoneCanPay]: {
        codeHash: '0xe09352af0066f3162287763ce4ddba9af6bfaeab198dc7ab37f8c71c9e68bb5b',
        hashType: 'type',
        cellDeps: [
          {
            cellDep: {
              depType: 'code',
              outPoint: {
                txHash: '0x5f93600038e2b2e64bff434f0456ec3f7a48cbe59f3c413161c20a765a7cdd7a',
                index: 8,
              },
            },
          },
        ],
      },
      [ccc.KnownScript.Secp256k1Blake160]: {
        codeHash: '0x9bd7e06f3ecf4be0f2fcd2188b23f1b9fcc88e5d4b65a8637b17723bbda3cce8',
        hashType: 'type',
        cellDeps: [
          {
            cellDep: {
              depType: 'depGroup',
              outPoint: {
                txHash: '0xd4db254e9012470a7d7cb3035f164dc2c9968884005fe09a4072ce692c770818',
                index: 0,
              },
            },
          },
        ],
      },
    },
  })
  const accounts = require(path.join(cli, 'account/account.json'))
  const [alice, bob] = accounts
    .slice(0, 2)
    .map((a) => new ccc.SignerCkbPrivateKey(client, a.privkey))
  const [owner, recipient] = await Promise.all(
    [alice, bob].map(async (signer) => (await signer.getRecommendedAddressObj()).script),
  )
  const codes = {}
  const script = (name, args = '0x') =>
    ccc.Script.from({ codeHash: ccc.hashCkb(binaries[name]), hashType: 'data2', args })
  const lock = script('lock')
  const dep = (tx, outPoint) => tx.addCellDeps({ outPoint, depType: 'code' })
  async function send(label, tx, fail, signer = alice) {
    await tx.completeInputsByCapacity(signer)
    await tx.completeFeeBy(signer, 1500n)
    const signed = await signer.signTransaction(tx)
    if (fail) {
      await assert.rejects(client.sendTransaction(signed), (e) => {
        assert.match(String(e), new RegExp('error code ' + fail + '\\b'))
        return true
      })
      console.log(label, 'rejected', fail)
      return
    }
    const hash = await client.sendTransaction(signed)
    for (let i = 0; i < 20; i++) {
      await sleep(120)
      await rpc('generate_block')
      const { tx_status, cycles } = await rpc('get_transaction', [hash])
      if (tx_status.status === 'committed') {
        console.log(label, hash, signed.toBytes().length, 'bytes', Number(cycles), 'cycles')
        return Promise.all(
          tx.outputs.map(async (_, index) => {
            const cell = await client.getCellLive({ txHash: hash, index }, true, true)
            assert(cell)
            assert.equal(cell.outputData, tx.outputsData[index])
            return cell
          }),
        )
      }
    }
    throw Error('Not committed: ' + label)
  }

  for (const group of [
    ['sudt', 'sudt-meta', 'lock'],
    ['xudt', 'xudt-meta', 'access-list'],
  ]) {
    const tx = ccc.Transaction.default()
    for (const name of group) tx.addOutput({ lock: owner }, binaries[name])
    const cells = await send('deploy ' + group.join(','), tx)
    group.forEach((name, i) => {
      codes[name] = cells[i].outPoint
      console.log(name, ccc.hashCkb(cells[i].outputData))
    })
  }

  for (const name of ['sudt', 'xudt']) {
    const codec = codecs[name]
    const make = async (signer = alice) => {
      const tx = ccc.Transaction.default()
      await tx.completeInputsAddOne(signer)
      for (const id of [name, name + '-meta', 'lock', ...(name === 'xudt' ? ['access-list'] : [])])
        dep(tx, codes[id])
      return tx
    }
    let tx = await make()
    let meta = script(name + '-meta', ccc.hashTypeId(tx.inputs[0], 0))
    const token = script(name, meta.hash())
    let list = script('access-list', meta.hash())
    const addMeta = (tx, supply, flags = 1, patch = {}) =>
      tx.addOutput(
        { lock, type: meta },
        codec.encode({
          flags,
          supply,
          decimals: 0,
          name: '0x',
          symbol: '0x',
          uri: '0x',
          extra: '0x',
          mint: { kind: 0, hash: owner.hash() },
          extensions: [],
          cap: 100n,
          admin: { kind: 0, hash: owner.hash() },
          access: name === 'xudt' ? { kind: 0, hash: recipient.hash() } : undefined,
          ...patch,
        }),
      )
    const addTokens = (tx, n, lock = owner) =>
      tx.addOutput({ lock, type: token }, ccc.numLeToBytes(n, 16))
    addMeta(tx, 100n)
    addTokens(tx, 90n)
    addTokens(tx, 10n, recipient)
    let [state, holding, gift] = await send(name + ' initial 100', tx)
    assert.equal(codec.decode(state.outputData).cap, 100n)

    // Encode unsupported hash types without the SDK normalizing the byte.
    // The authority hash matches the exact bytes, isolating the hash-type check.
    const rawScript = m.table({ codeHash: m.Byte32, hashType: m.Uint8, args: m.Bytes })
    const rawCodec = metaCodecs(rawScript)[name]
    const invalid = { codeHash: lock.codeHash, hashType: 3, args: '0x' }
    const badRole = { kind: 4, hash: ccc.hashCkb(rawScript.encode(invalid)), script: invalid }
    const invalidUpdates = [['admin', { admin: badRole }]]
    if (name === 'xudt')
      invalidUpdates.push(['extension', { extensions: [{ kind: 3, script: invalid }] }])
    for (const [field, patch] of invalidUpdates) {
      tx = await make()
      tx.addInput(state)
      const current = codec.decode(state.outputData)
      assert.equal(ccc.hexFrom(rawCodec.encode(current)), state.outputData)
      tx.addOutput({ lock, type: meta }, rawCodec.encode({ ...current, ...patch }))
      await send(name + ' invalid ' + field + ' hash type', tx, 30)
    }

    // Even the issuer cannot change precision on an otherwise valid update.
    tx = await make()
    tx.addInput(state)
    tx.addOutput(
      { lock, type: meta },
      codec.encode({ ...codec.decode(state.outputData), decimals: 8 }),
    )
    await send(name + ' immutable decimals', tx, 37)

    const rejectMint = async (label) => {
      const tx = await make()
      tx.addInput(state)
      addMeta(tx, 101n)
      addTokens(tx, 1n)
      await send(name + ' ' + label, tx, 35)
    }
    await rejectMint('over cap')
    tx = ccc.Transaction.default()
    tx.addInput(gift)
    dep(tx, codes[name])
    tx.addOutput({ lock: recipient }, '0x')
    await send(name + ' holder destruction 10', tx, undefined, bob)
    await rejectMint('still capped')

    for (const [label, supply, balance] of [
      ['protocol burn 10', 90n, 80n],
      ['remint 10', 100n, 90n],
    ]) {
      tx = await make()
      tx.addInput(state)
      tx.addInput(holding)
      tx.addOutput({ lock, type: meta }, codec.encode({ ...codec.decode(state.outputData), supply }))
      addTokens(tx, balance)
      const cells = await send(name + ' ' + label, tx)
      state = cells[0]
      holding = cells[1]
      assert.equal(codec.decode(state.outputData).supply, supply)
      if (supply === 90n) {
        const oldAdmin = { kind: 0, hash: owner.hash() }
        const newAdmin = { kind: 0, hash: recipient.hash() }
        // Each handover spends only the outgoing administrator's funding input.
        async function change(label, signer, patch, fail, issue = false) {
          const update = await make(signer)
          update.addInput(state)
          update.addOutput(
            { lock, type: meta },
            codec.encode({ ...codec.decode(state.outputData), ...patch }),
          )
          if (issue) addTokens(update, 1n, recipient)
          const cells = await send(name + ' ' + label, update, fail, signer)
          if (!fail) state = cells[0]
        }
        await change('rotate to Bob', alice, { admin: newAdmin })
        await change('old admin still mint', alice, { admin: oldAdmin }, 51)
        await change('admin cannot issue', bob, { supply: 91n }, 51, true)
        await change('unauthorized renunciation', alice, { admin: undefined }, 51)
        await change('mint cannot transfer under admin', alice, { mint: newAdmin }, 51)
        await change('mint cannot resign under admin', alice, { mint: undefined }, 51)
        await change('revoke mint', bob, { mint: undefined })
        await change('revoked mint', alice, { supply: 91n }, 50, true)
        await change('appoint and issue', bob, { mint: newAdmin, supply: 91n }, 50, true)
        await change('restore mint', bob, { mint: oldAdmin })
        await change('rotate back', bob, { admin: oldAdmin })
        if (name === 'sudt') {
          await change('renounce admin', alice, { admin: undefined })
          await change('cannot restore admin', alice, { admin: oldAdmin }, 50)
        }
      }
    }
    const aliceRole = { kind: 0, hash: owner.hash() }
    const bobRole = { kind: 0, hash: recipient.hash() }
    async function configure(label, signer, patch, fail) {
      const update = await make(signer)
      update.addInput(state)
      update.addOutput(
        { lock, type: meta },
        codec.encode({ ...codec.decode(state.outputData), ...patch }),
      )
      const cells = await send(label, update, fail, signer)
      if (!fail) state = cells[0]
    }
    if (name === 'sudt') {
      if (!compareShards) {
        await configure('sudt mint transfer', alice, { mint: bobRole })
        await configure('sudt old mint cannot resign', alice, { mint: undefined }, 51)
        await configure('sudt mint resign', bob, { mint: undefined })
        await configure('sudt cannot restore mint', bob, { mint: bobRole }, 50)
      }
      continue
    }

    // Alice holds Admin and Mint. Only Bob holds Access.
    assert.equal(codec.decode(state.outputData).access.hash, recipient.hash())
    await configure('access cannot resign under admin', bob, { access: undefined }, 51)
    await configure('access cannot pause', bob, { flags: 9 }, 51)
    await configure('admin pause', alice, { flags: 9 })
    await transfer('paused transfer', [], 45)
    await configure('access cannot resume', bob, { flags: 1 }, 51)
    await configure('revoke access while paused', alice, { access: undefined })
    await configure('admin resume without access', alice, { flags: 1 })
    assert.equal(codec.decode(state.outputData).access, undefined)
    await configure('restore access', alice, { access: { kind: 0, hash: recipient.hash() } })
    const entries = [owner.hash(), recipient.hash()].sort()
    function output(tx, start, end) {
      const range = { start: key(start), end: key(end) }
      tx.addOutput(
        { lock, type: list },
        shard.encode({ range, entries: entries.filter((h) => range.start <= h && h <= range.end) }),
      )
    }
    async function enable(signer, fail) {
      const tx = await make(signer)
      tx.addInput(state)
      addMeta(tx, 100n, 7)
      output(tx, 0n, max)
      return send(fail ? 'admin cannot enable' : 'enable whitelist', tx, fail, signer)
    }
    await enable(alice, 51)
    const active = await enable(bob)
    state = active[0]

    async function reshape(label, inputs, ranges, signer = bob, fail) {
      const tx = await make(signer)
      dep(tx, state.outPoint)
      inputs.forEach((cell) => tx.addInput(cell))
      ranges.forEach(([lo, hi]) => output(tx, lo, hi))
      return (await send(label, tx, fail, signer))?.slice(0, ranges.length)
    }
    const half = 1n << 255n
    await reshape(
      'admin cannot split',
      [active[1]],
      [
        [0n, half - 1n],
        [half, max],
      ],
      alice,
      51,
    )
    const [left, right] = await reshape(
      'split root',
      [active[1]],
      [
        [0n, half - 1n],
        [half, max],
      ],
    )
    const ranges = [[0n, half - 1n]]
    for (let depth = 2; depth <= 17; depth++) {
      const index = ranges.findIndex(
        ([lo, hi]) => lo <= BigInt(owner.hash()) && BigInt(owner.hash()) <= hi,
      )
      const [lo, hi] = ranges[index]
      const cut = (lo + hi + 1n) / 2n
      ranges.splice(index, 1, [lo, cut - 1n], [cut, hi])
    }
    const hot = await reshape('split left only to depth 17', [left], ranges)
    const shards = [...hot, right]
    assert.equal(shards.length, 18)
    assert.deepEqual(
      shards.flatMap((cell) => shard.decode(cell.outputData).entries),
      entries,
    )
    const proofs = shards.filter((cell) => shard.decode(cell.outputData).entries.length)
    assert.equal(proofs.length, 2)
    async function transfer(label, proofs, fail) {
      const tx = await make()
      dep(tx, state.outPoint)
      proofs.forEach((cell) => dep(tx, cell.outPoint))
      tx.addInput(holding)
      addTokens(tx, 10n, recipient)
      addTokens(tx, ccc.numFromBytes(holding.outputData) - 10n)
      const cells = await send(label, tx, fail)
      if (cells) holding = cells[1]
    }
    // Toggling pause must leave the existing whitelist and its proofs intact.
    await configure('admin pause with whitelist', alice, { flags: 15 })
    await transfer('paused despite valid proofs', proofs, 45)
    await configure('admin resume with whitelist', alice, { flags: 7 })
    await transfer('missing proof', proofs.slice(0, 1), 61)
    await transfer('reversed proofs', [...proofs].reverse(), 60)
    await transfer('cross-shard transfer', proofs)
    for (const [label, supply] of [
      ['cross-shard protocol burn', 90n],
      ['cross-shard remint', 100n],
    ]) {
      tx = await make()
      tx.addInput(state)
      tx.addInput(holding)
      proofs.forEach((cell) => dep(tx, cell.outPoint))
      addMeta(tx, supply, 7)
      addTokens(tx, 60n)
      addTokens(tx, 10n, recipient)
      const cells = await send(label, tx)
      state = cells[0]
      holding = cells[1]
    }
    const restored = await reshape('merge left only', hot, [[0n, half - 1n]])
    const merged = await reshape('merge root', [restored[0], right], [[0n, max]])
    assert.deepEqual(shard.decode(merged[0].outputData).entries, entries)
    await transfer('merged transfer', merged)
    async function disable(signer, fail) {
      const tx = await make(signer)
      tx.addInput(state)
      tx.addInput(merged[0])
      addMeta(tx, 100n)
      return send(fail ? 'admin cannot disable' : 'disable whitelist', tx, fail, signer)
    }
    await disable(alice, 51)
    state = (await disable(bob))[0]

    // Signed full-domain replacements, each leaf holding one distinct key.
    const starts = [0n, ...Array.from({ length: 256 }, (_, i) => 1n << BigInt(i))]
    const sparse = starts.map((lo, i) =>
      shard.encode({
        range: { start: key(lo), end: key((starts[i + 1] ?? max + 1n) - 1n) },
        entries: [key(lo)],
      }),
    )
    let live = []
    async function mode(label, flags, parts, signer = bob, fail) {
      const tx = await make(signer)
      tx.addInput(state)
      live.forEach((cell) => tx.addInput(cell))
      tx.addOutput({ lock, type: meta }, codec.encode({ ...codec.decode(state.outputData), flags }))
      for (const data of parts) tx.addOutput({ lock, type: list }, data)
      const cells = await send(label, tx, fail, signer)
      if (fail) return
      state = cells[0]
      live = cells.slice(1, 1 + parts.length)
    }
    if (!compareShards) {
      await mode('enable without bound list', 3, [], bob, 60)
      await mode('enable with incomplete coverage', 3, sparse.slice(1), bob, 61)
    }
    await mode('enable 257', 3, sparse)
    if (!compareShards) await mode('switch without replacement', 7, [], bob, 61)
    await mode('admin cannot switch', 7, sparse, alice, 51)
    await mode('switch 257', 7, sparse)
    await mode('disable 257', 1, [])

    // Stress the actual per-cell limit, including a lossless local round trip.
    const dense = Array.from({ length: 4096 }, (_, i) => key(BigInt(i) << 244n))
    const whole = shard.encode({ range: { start: key(0n), end: key(max) }, entries: dense })
    await mode('enable 4096 entries', 3, [whole])
    entries.splice(0, entries.length, ...dense)
    const halves = await reshape('split 4096', live, [
      [0n, half - 1n],
      [half, max],
    ])
    live = await reshape('merge 4096', halves, [[0n, max]])
    assert.deepEqual(shard.decode(live[0].outputData).entries, dense)
    await mode('disable 4096 entries', 1, [])

    // Mirror the dense debug workload on a signed chain. Populate two shards
    // per transaction, then consume all 40,960 entries in a single disable.
    const partitions = Array.from({ length: 16 }, (_, i) => ({
      start: key(BigInt(i) << 252n),
      end: key((BigInt(i + 1) << 252n) - 1n),
    }))
    await mode('enable 16 empty', 3, partitions.map((range) => shard.encode({ range, entries: [] })))
    for (let i = 0; i < partitions.length; i += 2) {
      tx = await make(bob)
      dep(tx, state.outPoint)
      for (const index of [i, i + 1]) {
        tx.addInput(live[index])
        const range = partitions[index]
        const keys = Array.from({ length: 2560 }, (_, j) => key(BigInt(range.start) + BigInt(j)))
        tx.addOutput({ lock, type: list }, shard.encode({ range, entries: keys }))
      }
      const filled = await send('fill pair ' + i / 2, tx, undefined, bob)
      live.splice(i, 2, ...filled.slice(0, 2))
    }
    assert.equal(live.reduce((n, cell) => n + shard.decode(cell.outputData).entries.length, 0), 40960)
    await mode('disable 40960 entries', 1, [])

    await mode('enable before renunciation', 3, [whole])
    await configure('pause before renunciation', alice, { flags: 11 })
    await configure('renounce while paused', alice, { admin: undefined })
    await configure('cannot restore admin', alice, { admin: { kind: 0, hash: owner.hash() } }, 50)
    await configure('cannot resume', alice, { flags: 3 }, 50)
    await mode('retained access disables list', 9, [])
    assert.equal(codec.decode(state.outputData).admin, undefined)
    tx = await make()
    tx.addInput(holding)
    dep(tx, state.outPoint)
    tx.addOutput({ lock: owner }, '0x')
    await send('paused holder destruction', tx)

    // A distinct zero-supply asset can reclaim both metadata and its active list.
    if (!compareShards) {
      tx = await make(alice)
      meta = script(name + '-meta', ccc.hashTypeId(tx.inputs[0], 0))
      list = script('access-list', meta.hash())
      addMeta(tx, 0n, 3)
      tx.addOutput({ lock, type: list }, whole)
      await send('admin cannot create active list for Bob', tx, 51, alice)
    }
    tx = await make(bob)
    meta = script(name + '-meta', ccc.hashTypeId(tx.inputs[0], 0))
    list = script('access-list', meta.hash())
    addMeta(tx, 0n, 3)
    for (const data of sparse) tx.addOutput({ lock, type: list }, data)
    const created = await send('create zero supply with 257', tx, undefined, bob)
    for (const signer of [bob, alice]) {
      tx = await make(signer)
      created.slice(0, 258).forEach((cell) => tx.addInput(cell))
      tx.addOutput({ lock: owner }, '0x')
      if (signer === bob) await send('access cannot reclaim meta', tx, 51, bob)
      else await send('destroy with 257', tx)
    }

    tx = await make(bob)
    meta = script(name + '-meta', ccc.hashTypeId(tx.inputs[0], 0))
    list = script('access-list', meta.hash())
    addMeta(tx, 0n, 3, { admin: undefined })
    tx.addOutput({ lock, type: list }, whole)
    const [adminless, root] = await send('create active list without admin', tx, undefined, bob)
    state = adminless
    live = [root]
    await mode('access disables list without admin', 1, [])
    tx = await make(bob)
    tx.addInput(state)
    tx.addOutput({ lock: recipient }, '0x')
    await send('no admin cannot reclaim', tx, 50, bob)
    if (compareShards) continue

    // Mint belongs to Alice, Access to Bob. A combined change needs both.
    await configure('mint cannot take access', alice, { mint: undefined, access: aliceRole }, 51)
    await configure('access cannot take mint', bob, { mint: bobRole, access: undefined }, 51)
    await configure('access transfer', bob, { access: aliceRole })
    await mode('old access cannot enable', 3, [whole], bob, 51)
    await mode('new access enables', 3, [whole], alice)
    await mode('new access disables', 1, [], alice)
    await configure('mint and access resign together', alice, { mint: undefined, access: undefined })
    await configure('cannot restore access', alice, { access: aliceRole }, 50)
    await configure('cannot restore mint', alice, { mint: aliceRole }, 50)

    // A separate asset starts with Admin and a delegated editor.
    tx = await make()
    meta = script(name + '-meta', ccc.hashTypeId(tx.inputs[0], 0))
    addMeta(tx, 0n, 1, { editor: bobRole })
    const [editable] = await send('create with delegated editor', tx)
    state = editable
    await configure('editor cannot resign under admin', bob, { editor: undefined }, 51)
    await configure('admin leaves editor in place', alice, { admin: undefined })
    await configure('new editor cannot authorize own appointment', alice, {
      editor: aliceRole, name: '0x41',
    }, 51)
    await configure('outgoing editor transfers and edits', bob, { editor: aliceRole, name: '0x42' })
    await configure('old editor cannot edit', bob, { name: '0x43' }, 51)
    await configure('new editor edits', alice, { name: '0x43' })
    await configure('editor resigns', alice, { editor: undefined })
    await configure('cannot restore editor', alice, { editor: bobRole }, 50)

    // Only Bob is whitelisted. Alice may authorize mint, but her holding cannot
    // be spent as part of that mint. A capacity-only input never needs proof.
    tx = await make()
    meta = script(name + '-meta', ccc.hashTypeId(tx.inputs[0], 0))
    list = script('access-list', meta.hash())
    const restrictedToken = script(name, meta.hash())
    addMeta(tx, 10n)
    tx.addOutput({ lock: owner, type: restrictedToken }, ccc.numLeToBytes(10n, 16))
    tx.addOutput({ lock: owner, type: restrictedToken }, ccc.numLeToBytes(0n, 16))
    const [initial, blocked, empty] = await send('create with zero holding', tx)
    state = initial
    live = []
    await mode('whitelist Bob only', 7, [
      shard.encode({ range: { start: key(0n), end: key(max) }, entries: [recipient.hash()] }),
    ])
    let bobHolding
    for (const mixed of [true, false]) {
      tx = await make()
      tx.addInput(state)
      if (mixed) tx.addInput(blocked)
      dep(tx, live[0].outPoint)
      addMeta(tx, 11n, 7)
      tx.addOutput({ lock: recipient, type: restrictedToken }, ccc.numLeToBytes(mixed ? 11n : 1n, 16))
      if (mixed) await send('mixed mint with excluded input', tx, 61)
      else {
        const [issued, minted] = await send('pure mint to Bob', tx)
        state = issued
        bobHolding = minted
      }
    }
    await mode('disable before redemption', 1, [])
    for (const [signer, cell, supply] of [[alice, blocked, 1n], [bob, bobHolding, 0n]]) {
      tx = await make(signer)
      tx.addInput(state)
      tx.addInput(cell)
      // Bob must hold Mint before he can finish the protocol burn.
      addMeta(tx, supply, 1, { mint: bobRole })
      const [next] = await send('redeem down to ' + supply, tx, undefined, signer)
      state = next
    }
    tx = await make()
    tx.addInput(state)
    tx.addOutput({ lock: owner }, '0x')
    await send('reclaim before zero cleanup', tx)
    tx = await make()
    tx.addInput(empty)
    tx.addOutput({ lock: owner, type: restrictedToken }, ccc.numLeToBytes(0n, 16))
    await send('zero transfer without meta', tx, 41)
    tx = await make()
    tx.addInput(empty)
    tx.addOutput({ lock: owner }, '0x')
    await send('zero cleanup after meta reclamation', tx)
  }
  console.log(compareShards ? 'OffCKB comparison PASS' : 'OffCKB PASS')
}

start().catch((e) => {
  console.error(e)
  process.exitCode = 1
})
