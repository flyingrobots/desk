import assert from 'node:assert/strict';
import test from 'node:test';
import {
  BID_THRESHOLD,
  createSeededRandom,
  DEBOUNCE_BOT_MS,
  DEBOUNCE_HUMAN_MS,
  DEBOUNCE_MENTION_MS,
  effectiveBidThreshold,
  extractMentionsSinceLastBotTurn,
  GroupChatRoom,
  MAX_CONSECUTIVE_BOTS,
  normalizeHumanInput,
  parseFloorBid,
  RECENCY_PENALTY,
  spokeInLastNTurns,
  TYPING_JITTER_MAX_MS,
  TYPING_JITTER_MIN_MS,
  VirtualScheduler,
} from '../dist/group-chat.js';

function humanMsg(text, mentions) {
  return {
    sender: { id: 'earthling', isHuman: true },
    text,
    ...(mentions ? { mentions } : {}),
  };
}

function fixedRandom(value) {
  return {
    intInclusive(min, max) {
      return Math.max(min, Math.min(max, value));
    },
  };
}

test('parseFloorBid parses [PASS], numeric [BID] scores, JSON bids, and clamps out-of-range scores to 0..10', () => {
  // Oracle: group-chat spec — bids return { pass: bool, score: 0..10 }.
  assert.deepEqual(parseFloorBid('[PASS]'), { pass: true, score: 0 });
  assert.deepEqual(parseFloorBid('  pass  nothing to add '), { pass: true, score: 0 });
  assert.deepEqual(parseFloorBid(''), { pass: true, score: 0 });
  assert.deepEqual(parseFloorBid('[BID 8] I can check the parser'), {
    pass: false,
    score: 8,
    reason: 'I can check the parser',
  });
  assert.deepEqual(parseFloorBid('BID: 9.5 - direct expertise'), {
    pass: false,
    score: 9.5,
    reason: 'direct expertise',
  });
  assert.deepEqual(parseFloorBid('{"pass":false,"score":14,"reason":"clamp high"}'), {
    pass: false,
    score: 10,
    reason: 'clamp high',
  });
  assert.deepEqual(parseFloorBid('{"pass":true,"score":9}'), { pass: true, score: 0 });
  assert.deepEqual(parseFloorBid('[HAND] legacy raise'), {
    pass: false,
    score: BID_THRESHOLD,
    reason: 'legacy raise',
  });
  assert.deepEqual(parseFloorBid('<think>\n[PASS]\nWait — unanswered human question on DSP.\n</think>\n[BID 8.5] synth filter cutoff'), {
    pass: false,
    score: 8.5,
    reason: 'synth filter cutoff',
  });
  assert.deepEqual(parseFloorBid('- **[BID 9]** direct follow-up'), {
    pass: false,
    score: 9,
    reason: 'direct follow-up',
  });
  assert.deepEqual(parseFloorBid('<think>Already covered.</think>\n- `[PASS]`'), {
    pass: true,
    score: 0,
  });
  assert.deepEqual(parseFloorBid('accidental conversational prose without a score'), {
    pass: true,
    score: 0,
  });
});

test('parseFloorBid rejects digit/date-prefixed pass prose and parses preamble-fenced JSON bids (P-8)', () => {
    assert.deepEqual(
      parseFloorBid('10 seconds ago Codex already answered this completely, so I will pass.'),
      { pass: true, score: 0 },
    );
    assert.deepEqual(
      parseFloorBid('2026-12-20: Nothing new to add here.'),
      { pass: true, score: 0 },
    );
    assert.deepEqual(
      parseFloorBid('Here is my bid:\n```json\n{"pass":false,"score":9,"reason":"direct match"}\n```'),
      { pass: false, score: 9, reason: 'direct match' },
    );
    assert.deepEqual(
      parseFloorBid('{"pass":false,"score":8,"reason":"clean json"}\nNote: {optional follow-up}'),
      { pass: false, score: 8, reason: 'clean json' },
    );
  assert.deepEqual(
    parseFloorBid('3 items were already covered earlier, passing.'),
    { pass: true, score: 0 },
  );
});

test('normalizeHumanInput extracts leading, multi-agent, @both, and inline mentions without matching emails', () => {
  const agents = ['codex', 'agy', 'local'];
  assert.deepEqual(normalizeHumanInput('@codex Explain this', agents), {
    prompt: 'Explain this',
    mentions: ['codex'],
  });
  assert.deepEqual(normalizeHumanInput('@codex @agy compare notes', agents), {
    prompt: 'compare notes',
    mentions: ['codex', 'agy'],
  });
  assert.deepEqual(normalizeHumanInput('@both hello', agents), {
    prompt: 'hello',
    mentions: ['codex', 'agy'],
  });
  assert.deepEqual(normalizeHumanInput('Codex, direct', agents), {
    prompt: 'direct',
    mentions: ['codex'],
  });
  assert.deepEqual(normalizeHumanInput('ask @local and @agy after foo@codex.com', agents), {
    prompt: 'ask @local and @agy after foo@codex.com',
    mentions: ['local', 'agy'],
  });
  assert.deepEqual(normalizeHumanInput('@unknown hello', agents), {
    prompt: 'hello',
    mentions: [],
    unknownPrefix: 'unknown',
  });
  assert.deepEqual(normalizeHumanInput('@typo @codex explain this', agents), {
    prompt: '@codex explain this',
    mentions: [],
    unknownPrefix: 'typo',
  });
});

test('rapid-fire human messages bundle within the 1500ms debounce window before evaluating the floor', async () => {
  // Oracle: spec DEBOUNCE_HUMAN_MS = 1500 resets on each human message so only one evaluation runs.
  const scheduler = new VirtualScheduler();
  const bidWindows = [];
  const generatedHistories = [];
  const room = new GroupChatRoom({
    scheduler,
    random: fixedRandom(1000),
    agents: () => [{
      id: 'codex',
      async bid(window) {
        bidWindows.push(window.map((m) => m.text));
        return { pass: false, score: 8 };
      },
      async generate(history) {
        generatedHistories.push(history.map((m) => m.text));
        return { text: 'Bundled reply' };
      },
    }],
  });

  room.onMessage(humanMsg('first thought'));
  await scheduler.advance(900);
  assert.equal(bidWindows.length, 0);

  room.onMessage(humanMsg('second thought'));
  await scheduler.advance(900);
  // 900ms since second message (< 1500ms): must still be debouncing.
  assert.equal(bidWindows.length, 0);

  await scheduler.advance(DEBOUNCE_HUMAN_MS - 900);
  assert.deepEqual(bidWindows, [['first thought', 'second thought']]);
  assert.equal(room.typingAgent, 'codex');

  await scheduler.advance(1000);
  assert.deepEqual(generatedHistories, [['first thought', 'second thought']]);
  assert.equal(room.history.at(-1)?.text, 'Bundled reply');
  room.stop();
  assert.equal(scheduler.hasPendingTimers(), false);
});

test('explicit human @mention shortens debounce to 300ms and skips parallel bidding', async () => {
  // Oracle: spec delay = 300 on human @mention and evaluate_floor deterministic @mention override.
  const scheduler = new VirtualScheduler();
  let bidsCalled = 0;
  const generated = [];
  const room = new GroupChatRoom({
    scheduler,
    random: fixedRandom(800),
    agents: () => ['codex', 'agy'].map((id) => ({
      id,
      async bid() {
        bidsCalled += 1;
        return { pass: true, score: 0 };
      },
      async generate(_history, _signal, options) {
        generated.push({ id, mentioned: options.mentioned });
        return { text: `Reply from ${id}` };
      },
    })),
  });

  room.onMessage(humanMsg('hey @agy take this'));
  await scheduler.advance(DEBOUNCE_MENTION_MS - 1);
  assert.equal(room.typingAgent, null);

  await scheduler.advance(1);
  assert.equal(bidsCalled, 0);
  assert.equal(room.typingAgent, 'agy');

  await scheduler.advance(800);
  assert.deepEqual(generated, [{ id: 'agy', mentioned: true }]);
});

test('multiple @mentions dispatch sequentially across bot turns via on_message before falling back to bidding', async () => {
  // Oracle: spec selected[0] dispatches first; subsequent mentioned bots trigger via on_message after DEBOUNCE_BOT_MS = 400.
  const scheduler = new VirtualScheduler();
  let bidRounds = 0;
  const spoken = [];
  const room = new GroupChatRoom({
    scheduler,
    random: fixedRandom(800),
    agents: () => ['codex', 'agy', 'local'].map((id) => ({
      id,
      async bid() {
        bidRounds += 1;
        return { pass: true, score: 0 };
      },
      async generate(_history, _signal, options) {
        spoken.push({ id, mentioned: options.mentioned });
        return { text: `${id} weighing in` };
      },
    })),
  });

  room.onMessage(humanMsg('thoughts?', ['codex', 'agy']));
  // First mention: 300ms debounce + 800ms jitter -> codex posts.
  await scheduler.advance(DEBOUNCE_MENTION_MS + 800);
  assert.deepEqual(spoken, [{ id: 'codex', mentioned: true }]);
  assert.equal(bidRounds, 0);

  // Second mention: 400ms bot debounce + 800ms jitter -> agy posts without bidding.
  await scheduler.advance(DEBOUNCE_BOT_MS + 800);
  assert.deepEqual(spoken, [
    { id: 'codex', mentioned: true },
    { id: 'agy', mentioned: true },
  ]);
  assert.equal(bidRounds, 0);

  // Third evaluation (consecutive_bot_turns = 2): mentions exhausted -> falls back to parallel bidding.
  await scheduler.advance(DEBOUNCE_BOT_MS);
  assert.equal(bidRounds, 3);
});

test('parallel bidding subtracts RECENCY_PENALTY over last 2 turns and escalates threshold by 1.5 per bot turn', async () => {
  // Oracle: effective_threshold = 7 + consecutive_bot_turns * 1.5; penalty = 2 if agent spoke in last 2 turns.
  assert.equal(effectiveBidThreshold(0), 7);
  assert.equal(effectiveBidThreshold(1), 8.5);
  assert.equal(effectiveBidThreshold(2), 10);
  assert.equal(RECENCY_PENALTY, 2);

  const scheduler = new VirtualScheduler();
  const winners = [];
  // Round 0 (threshold 7.0): codex bids 8 (net 8), agy bids 7.5 (net 7.5), local passes -> codex wins.
  // Round 1 (threshold 8.5): codex bids 10 (spoke 1 turn ago -> 10 - 2 = 8 < 8.5!), agy bids 9 (net 9 >= 8.5), local bids 8 (net 8 < 8.5) -> agy wins.
  // Round 2 (threshold 10.0): codex bids 10 (spoke 2 turns ago -> 10 - 2 = 8 < 10), agy bids 10 (spoke 1 turn ago -> 10 - 2 = 8 < 10), local bids 9.5 (net 9.5 < 10) -> nobody wins, side-chat fizzles out.
  const scoresByTurn = [
    { codex: { pass: false, score: 8 }, agy: { pass: false, score: 7.5 }, local: { pass: true, score: 10 } },
    { codex: { pass: false, score: 10 }, agy: { pass: false, score: 9 }, local: { pass: false, score: 8 } },
    { codex: { pass: false, score: 10 }, agy: { pass: false, score: 10 }, local: { pass: false, score: 9.5 } },
  ];
  let round = 0;

  const room = new GroupChatRoom({
    scheduler,
    random: fixedRandom(800),
    agents: () => ['codex', 'agy', 'local'].map((id) => ({
      id,
      async bid() {
        return scoresByTurn[round][id];
      },
      async generate() {
        round += 1;
        winners.push(id);
        return { text: `turn from ${id}` };
      },
    })),
  });

  room.onMessage(humanMsg('open question'));
  await scheduler.advance(10_000);
  assert.deepEqual(winners, ['codex', 'agy']);
  assert.equal(room.consecutiveBotTurns, 2);
  assert.equal(spokeInLastNTurns('codex', room.history, 2), true);
  assert.equal(spokeInLastNTurns('agy', room.history, 2), true);
  assert.equal(spokeInLastNTurns('local', room.history, 2), false);
});

test('consecutive bot turns stop at MAX_CONSECUTIVE_BOTS = 3 until a human breaks the silence', async () => {
  // Oracle: spec MAX_CONSECUTIVE_BOTS = 3 hard ceiling without human input; human message resets consecutive_bot_turns = 0.
  assert.equal(MAX_CONSECUTIVE_BOTS, 3);
  const scheduler = new VirtualScheduler();
  const winners = [];
  let evaluations = 0;
  const room = new GroupChatRoom({
    scheduler,
    random: fixedRandom(800),
    agents: () => ['codex', 'agy', 'local', 'claude'].map((id) => ({
      id,
      async bid() {
        evaluations += 1;
        return { pass: false, score: 10 };
      },
      async generate() {
        winners.push(id);
        return { text: `${id} message` };
      },
    })),
  });

  room.onMessage(humanMsg('kickoff'));
  await scheduler.advance(20_000);
  // Exactly 3 bots speak (codex -> agy -> local); 4th evaluation never runs because consecutive_bot_turns reached 3.
  assert.deepEqual(winners, ['codex', 'agy', 'local']);
  assert.equal(room.consecutiveBotTurns, 3);
  assert.equal(evaluations, 12); // 3 evaluations * 4 agents; 0 evaluations after 3rd bot turn.

  // Human speaks again -> resets consecutive_bot_turns to 0 and resumes floor evaluation.
  room.onMessage(humanMsg('human breaks silence'));
  assert.equal(room.consecutiveBotTurns, 0);
  await scheduler.advance(DEBOUNCE_HUMAN_MS + 800);
  assert.equal(winners.length, 4);
});

test('human message during typing jitter aborts before generation starts and clears typing indicator', async () => {
  // Oracle: spec sleep(jitter_ms, signal) is abortable; if aborted or epoch changed, emit_typing_indicator(agent, false) and return.
  const scheduler = new VirtualScheduler();
  const typingEvents = [];
  let generateCalls = 0;
  const room = new GroupChatRoom({
    scheduler,
    random: fixedRandom(2000),
    callbacks: {
      onTypingIndicator(id, typing) {
        typingEvents.push([id, typing]);
      },
    },
    agents: () => [{
      id: 'codex',
      async bid() {
        return { pass: false, score: 9 };
      },
      async generate() {
        generateCalls += 1;
        return { text: ' reply' };
      },
    }],
  });

  room.onMessage(humanMsg('initial'));
  await scheduler.advance(DEBOUNCE_HUMAN_MS);
  assert.equal(room.typingAgent, 'codex');
  assert.deepEqual(typingEvents, [['codex', true]]);

  // Advance 500ms into the 2000ms typing jitter, then human speaks again.
  await scheduler.advance(500);
  room.onMessage(humanMsg('actually wait'));
  await scheduler.advance(0);
  assert.equal(room.typingAgent, null);
  assert.deepEqual(typingEvents, [['codex', true], ['codex', false]]);
  assert.equal(generateCalls, 0);

  // After the new 1500ms debounce + 2000ms jitter, codex generates once on the combined history.
  await scheduler.advance(DEBOUNCE_HUMAN_MS + 2000);
  assert.equal(generateCalls, 1);
});

test('human message during generation aborts in-flight stream and drops late reply via atomic epoch guard', async () => {
  // Oracle: spec atomic commit guard drops reply if signal.aborted OR epoch != expected_epoch during generation.
  const scheduler = new VirtualScheduler();
  const posted = [];
  const typingEvents = [];
  let firstSignal;
  let finishFirstGeneration;

  const room = new GroupChatRoom({
    scheduler,
    random: fixedRandom(800),
    callbacks: {
      onTypingIndicator(id, typing) {
        typingEvents.push([id, typing]);
      },
      onPostMessage(id, reply) {
        posted.push([id, reply]);
      },
    },
    agents: () => [{
      id: 'codex',
      async bid() {
        return { pass: false, score: 9 };
      },
      async generate(history, signal) {
        if (firstSignal === undefined) {
          firstSignal = signal;
          // Deliberately ignore abort and resolve late to verify the atomic epoch/signal commit guard!
          return await new Promise((resolve) => {
            finishFirstGeneration = () => resolve({ text: 'STALE REPLY' });
          });
        }
        return { text: `Fresh reply to ${history.filter((m) => m.sender.isHuman).map((m) => m.text).join(' + ')}` };
      },
    }],
  });

  room.onMessage(humanMsg('part A'));
  await scheduler.advance(DEBOUNCE_HUMAN_MS + 800);
  assert.ok(firstSignal !== undefined);
  assert.equal(firstSignal.aborted, false);

  // Human interrupts mid-generation!
  room.onMessage(humanMsg('part B'));
  assert.equal(firstSignal.aborted, true);
  assert.equal(room.typingAgent, null);

  // Late completion from the aborted first generation arrives and MUST be dropped!
  finishFirstGeneration();
  await scheduler.advance(100);
  assert.deepEqual(posted, []);
  assert.equal(room.history.some((m) => m.text === 'STALE REPLY'), false);

  // New epoch completes cleanly with fresh reply to both human messages.
  await scheduler.advance(DEBOUNCE_HUMAN_MS + 800);
  assert.deepEqual(posted, [['codex', 'Fresh reply to part A + part B']]);
});

for (const target of ['codex', 'earthling']) {
  test(`Grok can hand off to @${target} before signing off`, () => {
    const result = extractMentionsSinceLastBotTurn([
      humanMsg('Who is next?'),
      { sender: { id: 'grok', isHuman: false }, text: `I am Grok.\nYour turn.\n@${target}\nGrok out.` },
    ], ['grok', 'codex']);
    assert.deepEqual(result, target === 'earthling'
      ? { agents: [], yieldToHuman: true }
      : { agents: ['codex'], yieldToHuman: false });
  });
}

test('bot trailing @earthling handoff yields the floor while mid-sentence @agent prose does not skip bidding', () => {
  const agents = ['codex', 'agy'];
  const midSentence = extractMentionsSinceLastBotTurn([
    humanMsg('who wrote this?'),
    { sender: { id: 'codex', isHuman: false }, text: 'Done. The file is by @agy.' },
  ], agents);
  assert.deepEqual(midSentence, { agents: [], yieldToHuman: false });

  const explicitHandoff = extractMentionsSinceLastBotTurn([
    humanMsg('review please'),
    { sender: { id: 'codex', isHuman: false }, text: 'Parser looks clean.\n@agy' },
  ], agents);
  assert.deepEqual(explicitHandoff, { agents: ['agy'], yieldToHuman: false });

  const earthlingHandoff = extractMentionsSinceLastBotTurn([
    humanMsg('should we ship?'),
    { sender: { id: 'codex', isHuman: false }, text: 'Your call.\n@earthling' },
  ], agents);
  assert.deepEqual(earthlingHandoff, { agents: [], yieldToHuman: true });
});

test('generated message, interruption, and bid schedules preserve epoch atomicity, jitter bounds, and the 3-bot ceiling', async () => {
  // Quantified property test (TESTING_STANDARDS.md Rules 5 & 12):
  // Replay a single seed with: SEED=<n> node --test test/group-chat.test.mjs
  const baseSeed = Number(process.env.SEED ?? 20261219);
  let totalHumanBursts = 0;
  let totalInterruptions = 0;
  let totalBotPosts = 0;

  for (let trial = 0; trial < 120; trial += 1) {
    const seed = (baseSeed + trial * 7919) >>> 0;
    const rng = createSeededRandom(seed);
    const replayHint = `Replay: SEED=${seed} node --test test/group-chat.test.mjs`;
    const scheduler = new VirtualScheduler();
    const observedJitters = [];
    const jitterRng = {
      intInclusive(min, max) {
        const value = rng.intInclusive(min, max);
        observedJitters.push(value);
        return value;
      },
    };

    const agentIds = ['codex', 'agy', 'local', 'claude'];
    const pendingGenerations = [];
    const room = new GroupChatRoom({
      scheduler,
      random: jitterRng,
      agents: () => agentIds.map((id) => ({
        id,
        async bid() {
          const pass = rng.intInclusive(0, 3) === 0;
          return { pass, score: pass ? 0 : rng.intInclusive(4, 10) };
        },
        async generate(_history, signal) {
          const epochAtStart = room.epoch;
          const slow = rng.intInclusive(0, 2) === 0;
          if (!slow) {
            return { text: `${id}@epoch-${epochAtStart}` };
          }
          return await new Promise((resolve) => {
            const timer = scheduler.setTimer(rng.intInclusive(200, 1800), () => {
              resolve({ text: `${id}@epoch-${epochAtStart}` });
            });
            pendingGenerations.push({ signal, epochAtStart, resolve, timer });
          });
        },
      })),
    });

    const steps = rng.intInclusive(6, 16);
    for (let step = 0; step < steps; step += 1) {
      const mentions = rng.intInclusive(0, 3) === 0
        ? [agentIds[rng.intInclusive(0, agentIds.length - 1)]]
        : undefined;
      if (room.isBusy) totalInterruptions += 1;
      totalHumanBursts += 1;
      room.onMessage(humanMsg(`h-${step}`, mentions));
      const waitMs = rng.intInclusive(100, 7500);
      await scheduler.advance(waitMs);
      // Try resolving any aborted slow generations late to try to violate atomic commit!
      while (pendingGenerations.length > 0) {
        const item = pendingGenerations.pop();
        if (item.signal.aborted) {
          item.timer.cancel();
          item.resolve({ text: `STALE@${item.epochAtStart}` });
        }
      }
    }
    await scheduler.advance(20_000);

    // Invariant 1: Every jitter sample lies within the specified [800, 2500] ms bounds (independent literal oracle).
    for (const j of observedJitters) {
      assert.ok(j >= 800 && j <= 2500, `${replayHint}: jitter ${j} out of [800, 2500] bounds`);
    }
    // Invariant 2: Zero stale/aborted generations ever enter room history, and no >3 consecutive bot turns ever occur.
    let consecutiveBots = 0;
    for (const entry of room.history) {
      assert.doesNotMatch(entry.text, /^STALE@/u, `${replayHint}: stale generation leaked into history`);
      if (entry.sender.isHuman) {
        consecutiveBots = 0;
      } else {
        totalBotPosts += 1;
        consecutiveBots += 1;
        assert.ok(
          consecutiveBots <= 3,
          `${replayHint}: observed ${consecutiveBots} consecutive bot turns (> 3)`,
        );
      }
    }
    // Invariant 3: Room settles cleanly with typing indicator off when idle.
    assert.equal(room.typingAgent, null, `${replayHint}: typing indicator stuck after settling`);
  }

  // Corpus classification sanity check: ensure the 120 trials exercised bursts, mid-flight interruptions, and bot commits.
  assert.ok(totalHumanBursts >= 700);
  assert.ok(totalInterruptions >= 50);
  assert.ok(totalBotPosts >= 100);
});

test('GroupChatRoom catches generate() rejections and AbortError without unhandledRejection or wedging isBusy (P-6)', async (t) => {
  const unhandled = [];
  const onUnhandled = (reason) => {
    unhandled.push(reason);
  };
  process.on('unhandledRejection', onUnhandled);
  t.after(() => {
    process.off('unhandledRejection', onUnhandled);
  });

  const scheduler = new VirtualScheduler();
  const genFailures = [];
  let mode = 'provider_throw';
  const room = new GroupChatRoom({
    scheduler,
    random: fixedRandom(800),
    callbacks: {
      onGenerateFailure(agentId, error) {
        genFailures.push({ agentId, error });
      },
    },
    agents: () => [
      {
        id: 'codex',
        async bid() {
          return { pass: false, score: 9 };
        },
        async generate(_history, signal) {
          if (mode === 'provider_throw') {
            throw new Error('HTTP 503 provider overloaded');
          }
          if (mode === 'abort_reject') {
            return await new Promise((_resolve, reject) => {
              signal.addEventListener(
                'abort',
                () => reject(new DOMException('The operation was aborted.', 'AbortError')),
                { once: true },
              );
            });
          }
          return { text: 'Recovered reply' };
        },
      },
    ],
  });

  // 1. Provider throw must not emit unhandledRejection and must reset room.isBusy to false.
  room.onMessage({ sender: { id: 'james', isHuman: true }, text: 'hello' });
  await scheduler.advance(1500 + 850);
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(unhandled.length, 0);
  assert.equal(room.isBusy, false);
  assert.deepEqual(genFailures, [{ agentId: 'codex', error: 'HTTP 503 provider overloaded' }]);

  // 2. Standard AbortError rejection on mid-generation human interrupt must suppress quietly.
  mode = 'abort_reject';
  room.onMessage({ sender: { id: 'james', isHuman: true }, text: 'start slow turn' });
  await scheduler.advance(1500 + 850);
  assert.equal(room.isBusy, true);
  mode = 'ok';
  room.onMessage({ sender: { id: 'james', isHuman: true }, text: 'interrupt and recover' });
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(unhandled.length, 0);
  assert.equal(genFailures.length, 1);

  await scheduler.advance(1500 + 850 + 500);
  assert.equal(room.history.at(-1)?.text, 'Recovered reply');
  assert.equal(room.isBusy, false);
});

test('Multi-@mention queue dispatches remaining addressed agents when an earlier target declines or throws (P-7)', async () => {
  const scheduler = new VirtualScheduler();
  const posted = [];
  const room = new GroupChatRoom({
    scheduler,
    random: fixedRandom(800),
    callbacks: {
      onPostMessage(agentId, text) {
        posted.push({ agentId, text });
      },
    },
    agents: () => [
      {
        id: 'codex',
        async bid() {
          return { pass: true, score: 0 };
        },
        async generate() {
          throw new Error('codex offline');
        },
      },
      {
        id: 'agy',
        async bid() {
          return { pass: true, score: 0 };
        },
        async generate() {
          return { text: '', declined: true };
        },
      },
      {
        id: 'local',
        async bid() {
          return { pass: true, score: 0 };
        },
        async generate() {
          return { text: 'local handled the multi-mention' };
        },
      },
    ],
  });

  room.onMessage({
    sender: { id: 'james', isHuman: true },
    text: 'check status',
    mentions: ['codex', 'agy', 'local'],
  });
  await scheduler.advance(300 + 800 + 400 + 800 + 400 + 800 + 500);
  assert.deepEqual(posted, [{ agentId: 'local', text: 'local handled the multi-mention' }]);
  assert.equal(room.consecutiveBotTurns, 1);
});

test('GroupChatRoom enforces 1499/1500ms debounce boundary, invalidates held bot debounce on human speech, and aborts re-entrant stop() (P-12)', async () => {
  const scheduler = new VirtualScheduler();
  const bidFailures = [];
  let bidFiredAt1499 = false;
  let stopOnPost = false;

  let room;
  room = new GroupChatRoom({
    scheduler,
    random: fixedRandom(800),
    callbacks: {
      onBidFailures(failures) {
        bidFailures.push(...failures);
      },
      onPostMessage() {
        if (stopOnPost) {
          room.stop();
        }
      },
    },
    agents: () => [
      {
        id: 'codex',
        async bid() {
          bidFiredAt1499 = true;
          throw new Error('codex bid socket reset');
        },
        async generate() {
          return { text: 'codex reply' };
        },
      },
      {
        id: 'agy',
        async bid() {
          return { pass: true, score: 0, error: 'agy bid timeout' };
        },
        async generate() {
          return { text: 'agy reply' };
        },
      },
      {
        id: 'local',
        async bid() {
          return { pass: false, score: 9 };
        },
        async generate() {
          return { text: 'local reply' };
        },
      },
    ],
  });

  // 1. Exact 1499 ms vs 1500 ms boundary + mixed throw & { error } bid failure reporting.
  room.setBotDebounceHold(true);
  room.onMessage({ sender: { id: 'james', isHuman: true }, text: 'check boundary' });
  await scheduler.advance(1499);
  assert.equal(bidFiredAt1499, false);
  await scheduler.advance(1);
  assert.equal(bidFiredAt1499, true);
  assert.equal(bidFailures.length, 2);

  // 2. Hold bot-to-bot debounce after local posts, then speak as human while held -> releasing hold must not fire stale epoch.
  room.setBotDebounceHold(true);
  await scheduler.advance(800);
  assert.equal(room.history.at(-1)?.text, 'local reply');
  assert.equal(room.isBotDebounceHeld(), true);

  room.onMessage({ sender: { id: 'james', isHuman: true }, text: 'human supersedes held bot turn' });
  assert.equal(room.isBotDebounceHeld(), false);
  room.setBotDebounceHold(false);

  // 3. Re-entrant room.stop() inside onPostMessage must prevent appending the bot message to room.history.
  stopOnPost = true;
  const historyLenBefore = room.history.length;
  await scheduler.advance(1500 + 800);
  assert.equal(room.history.length, historyLenBefore);
  assert.equal(room.isBusy, false);
});

test('GroupChatRoom falls back to parallel bidding after partial multi-@mention decline, fires onRoundSettled at 3-bot ceiling, honors initialHistory bot streak, and matches mixed-case agent IDs (P-7r2, BP-F-6)', async () => {
  const scheduler = new VirtualScheduler();
  let settledCount = 0;
  let localBidCalls = 0;
  const spoken = [];

  const room = new GroupChatRoom({
    scheduler,
    random: fixedRandom(800),
    callbacks: {
      onRoundSettled() {
        settledCount += 1;
      },
    },
    agents: () => [
      {
        id: 'Codex',
        async bid() {
          return { pass: true, score: 0 };
        },
        async generate() {
          return { text: '', declined: true };
        },
      },
      {
        id: 'agy',
        async bid() {
          return { pass: false, score: 10 };
        },
        async generate() {
          spoken.push('agy');
          return { text: 'agy reply' };
        },
      },
      {
        id: 'local',
        async bid() {
          localBidCalls += 1;
          return { pass: false, score: 10 };
        },
        async generate() {
          spoken.push('local');
          return { text: 'local follow-up' };
        },
      },
      {
        id: 'helper',
        async bid() {
          return { pass: false, score: room.consecutiveBotTurns >= 2 ? 10 : 9 };
        },
        async generate() {
          spoken.push('helper');
          return { text: 'helper third bot turn' };
        },
      },
    ],
  });

  // @codex @agy where Codex declines, agy replies (bot 1), then parallel bidding lets local (bot 2) and helper (bot 3, score 10 >= threshold 10) speak, hitting MAX_CONSECUTIVE_BOTS=3 and firing onRoundSettled!
  room.onMessage({ sender: { id: 'james', isHuman: true }, text: '@codex @agy thoughts?' });
  await scheduler.advance(300 + 800); // Codex declines
  await scheduler.advance(400 + 800); // agy speaks (bot 1)
  await scheduler.advance(400 + 800); // parallel bidding runs -> local speaks (bot 2)
  assert.ok(localBidCalls >= 1, 'follow-up turn after partial @mention decline must run parallel bidding');
  await scheduler.advance(400 + 800); // parallel bidding runs -> helper speaks (bot 3) -> hits MAX_CONSECUTIVE_BOTS = 3!
  assert.deepEqual(spoken, ['agy', 'local', 'helper']);
  assert.equal(room.consecutiveBotTurns, 3);
  assert.equal(settledCount, 1, 'hitting MAX_CONSECUTIVE_BOTS = 3 must invoke onRoundSettled');

  // initialHistory ending in 2 bot messages initializes consecutiveBotTurns = 2, and mixed-case 'Codex' agent ID matches '@Codex'.
  const seededRoom = new GroupChatRoom({
    scheduler,
    random: fixedRandom(800),
    initialHistory: [
      { sender: { id: 'james', isHuman: true }, text: 'hi' },
      { sender: { id: 'agy', isHuman: false }, text: 'one' },
      { sender: { id: 'local', isHuman: false }, text: 'two' },
    ],
    agents: () => [
      {
        id: 'Codex',
        async bid() { return { pass: true, score: 0 }; },
        async generate() {
          spoken.push('Codex-mixed');
          return { text: 'mixed case matched' };
        },
      },
    ],
  });
  assert.equal(seededRoom.consecutiveBotTurns, 2);
  seededRoom.onMessage({ sender: { id: 'james', isHuman: true }, text: '@Codex ping' });
  await scheduler.advance(300 + 800);
  assert.equal(spoken.at(-1), 'Codex-mixed');

  // >15-line rapid-fire human burst preserves @mention from line 1, and late-settling cancelled generate() does not clear new typing indicator.
  let releaseStaleGenerate;
  const typingEvents = [];
  const dispatched = [];
  let holdFirst = true;
  const burstRoom = new GroupChatRoom({
    scheduler,
    random: fixedRandom(800),
    callbacks: {
      onTypingIndicator(id, typing) {
        typingEvents.push([id, typing]);
      },
    },
    agents: () => [
      {
        id: 'codex',
        async bid() { return { pass: true, score: 0 }; },
        async generate() {
          dispatched.push('codex');
          if (holdFirst) {
            holdFirst = false;
            await new Promise((resolve) => { releaseStaleGenerate = resolve; });
            return { text: 'stale reply' };
          }
          return { text: 'fresh reply' };
        },
      },
    ],
  });

  burstRoom.onMessage({ sender: { id: 'james', isHuman: true }, text: '@codex line 1' });
  for (let i = 2; i <= 17; i += 1) {
    await scheduler.advance(100);
    burstRoom.onMessage({ sender: { id: 'james', isHuman: true }, text: `line ${i}` });
  }
  await scheduler.advance(1500 + 800);
  assert.deepEqual(dispatched, ['codex'], '17-line burst must preserve @codex mention from line 1');

  // Interrupt while codex's first generate() is still in flight, enter new typing jitter for codex, then settle old generate() -> typingAgent must stay 'codex'!
  burstRoom.onMessage({ sender: { id: 'james', isHuman: true }, text: '@codex second turn' });
  await scheduler.advance(350); // past 300ms mention debounce, inside 800ms typing jitter
  assert.equal(burstRoom.typingAgent, 'codex');
  releaseStaleGenerate();
  await Promise.resolve();
  await Promise.resolve();
  assert.equal(burstRoom.typingAgent, 'codex', 'late-settling cancelled generate() must not clear new epoch typingAgent');
});
