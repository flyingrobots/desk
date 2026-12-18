// Read only a trusted Desk checkout. Run with Node 24. No project, tool, network or compiler calls.
// The method bodies come from Desk 5f9ab796. This probe models a local kit with synthetic fixtures.
import assert from 'node:assert/strict'
import { mkdtemp, mkdir, writeFile, rm, readFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { resolve, join } from 'node:path'
import { stripTypeScriptTypes } from 'node:module'

const root = resolve(process.argv[2] ?? '.')
const source = name => readFile(join(root,'src',name + '.ts'), 'utf8')
const current = await source('node-pure-tools')
const project = await source('project-files')
const protocol = await source('pure-tool-protocol')
const excerpt = (text, start, end) => {
  const i = text.indexOf(start)
  const j = text.indexOf(end, i + 1)
  assert(i !== -1 && j > i, 'Source layout differs from Desk 5f9ab796')
  return text.slice(i,j)
}
const fixture = [
  "import { constants } from 'node:fs'",
  "import { access, open } from 'node:fs/promises'",
  "import { join } from 'node:path'",
  "import { randomUUID } from 'node:crypto'",
  excerpt(protocol,'export const TOOL_NAME','export type ToolRequest'),
  excerpt(protocol,'export function object','export type AgentToolCall'),
  excerpt(project,'function nameFor','function decodeResult'),
  'export { nameFor }',
  excerpt(current,'const MAX_RELEASE_BYTES','function hash'),
  excerpt(current,'async function boundedFile','function command'),
  excerpt(current,'function validSummary','\n}').concat('\n}'),
  'const catalogEntry = x => x',
  'export class Fixture {',
  excerpt(current, '  async chatSession(', '\n  async shelf('),
  excerpt(current, '  async authorize(', '\n  private creationReceipt'),
  excerpt(current,'  private async sdkPin(', '  private async catalog('),
  '}'
].join('\n')
const encoded = Buffer.from(stripTypeScriptTypes(fixture)).toString('base64')
const {Fixture, nameFor} = await import('data:text/javascript;base64,' + encoded)
const kit = await mkdtemp(join(tmpdir(),'desk-local-probe-'))
try {
  const create = async (name,body='') => {
    const path = join(kit,name)
    await mkdir(resolve(path,'..'),{recursive:true})
    await writeFile(path,body,{mode:0o700})
  }
  for (const item of ['files/std-files','amblicit','desk-pure-tool','provider/provider-manifest.echo.json',
                      'sdk/project/executable-operation-package.cbor','sdk/project/verification-report.cbor',
                      'sdk/vendor/desk/manifest.cbor']) await create(item)
  const f = new Fixture()
  f.directory = kit
  f.catalog = async () => []
  const files = ['plan.ambyte','notes/today.txt'].map(path => ({path, name:nameFor(path), revision:1}))
  const read = []
  f.project = { read:async () => ({name:'test',files}), transact:async (_,ops) => {read.push(...ops);return []} }
  const caller = {agent:'ada', invocation:'test'}
  const result = await f.chatSession('Use plan.ambyte and notes/today.txt', caller)
  console.log('Implicit file reads',JSON.stringify(read))
  assert.deepEqual(read.map(v => v.path),['plan.ambyte'])
  assert.match(result.capabilities, /source compilation unavailable/)
  assert.match(result.capabilities, /To author a file writer/)
  console.log('No SDK • file writer advice remains')
  const request = await f.authorize({kind:'create',name:'demo',goal:'Check UTF-8'}, caller, ()=>{}, new AbortController().signal)
  assert.match(request.prompt,/summary and source strings only/)
  await assert.rejects(request.finish(JSON.stringify({summary:'Check UTF-8',source:'example'})), /Ambyte expression and short summary/)
  console.log('No SDK • asked for source, required expression')
  await create('sdk/desk-pure-tool')
  await create('sdk/desk.application.json')
  await create('sdk/vendor/desk/manifest.sha256','sha256:' + 'a'.repeat(64))
  assert.match((await f.chatSession()).capabilities, /Desk SDK source enabled/)
  f.catalog = async () => Array.from({length:64},(_,index) => ({name:'fixture'+index}))
  const full = await f.chatSession()
  assert.match(full.capabilities, /authoring unavailable/)
  assert.match(full.capabilities, /To author a file writer/)
  console.log('Full shelf • file writer advice remains')
  f.catalog = async () => []
  for(let i=0;i<1000;i++) files.push({path:'notes/'+i+'.txt',name:'/notes/'+i+'.txt',revision:1})
  const minimal = await f.chatSession('',caller)
  assert.match(minimal.capabilities, /Ask for a smaller selection/)
  console.log('No selection and 1,002 entries • advice to shrink selection remains')
} finally {
  await rm(kit, { recursive: true, force: true })
}
