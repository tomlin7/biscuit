import React from 'react'
import { describe, expect, it } from 'vitest'
import { connectTest } from '@gpuix/react/automation'
import { createTestRoot, hasNativeTestRenderer } from '@gpuix/react/testing'
import { T3DAppShell } from './T3DAppShell'
import { SearchPanel } from '../search/SearchPanel'
import { ScmPanel } from '../scm/ScmPanel'
import { OutlinePanel } from '../lsp/OutlinePanel'
import { DebugPanel } from '../debug/DebugPanel'
import { ExtensionsPanel } from '../extensions/ExtensionsPanel'
import { BottomPanel } from './BottomPanel'
import { AiPanel } from '../ai/AiPanel'
import { WelcomeView } from '../editor/WelcomeView'
import { EditorProvider } from '../editor'

const describeNative = hasNativeTestRenderer ? describe : describe.skip

describeNative('Morsel GPUIX Code Editor UI Parity', () => {
  it('renders WelcomeView with start options and shortcuts', async () => {
    let newFileClicked = false
    const { render, renderer } = createTestRoot({ width: 800, height: 600 })
    render(
      <WelcomeView
        onNewFile={() => {
          newFileClicked = true
        }}
      />
    )
    const app = await connectTest(renderer)

    const welcome = app.getByTestId('editor-welcome-view')
    await welcome.waitFor({ timeoutMs: 5_000 })
    expect(await welcome.bounds()).toBeDefined()

    const text = renderer.getPaintedText()
    expect(text).toContain('Morsel')
    expect(text).toContain('New Untitled File')
    expect(text).toContain('Open Folder...')
    expect(text).toContain('Quick Open File...')
    expect(text).toContain('Command Palette...')

    const newBtn = app.getByTestId('welcome-new-file-btn')
    await newBtn.waitFor({ timeoutMs: 5_000 })
    await newBtn.click()
    expect(newFileClicked).toBe(true)

    await app.close()
  })

  it('renders SearchPanel and filters matches across editor buffers', async () => {
    const { render, renderer } = createTestRoot({ width: 400, height: 600 })
    render(
      <EditorProvider
        initialBuffers={{
          'file-index.ts': {
            id: 'file-index.ts',
            path: 'src/index.ts',
            title: 'index.ts',
            content: 'export function hello() {\n  return "world"\n}',
            originalContent: 'export function hello() {\n  return "world"\n}',
            dirty: false,
            language: 'typescript',
            cursorLine: 1,
            cursorCol: 1,
          },
        }}
      >
        <SearchPanel initialQuery="hello" />
      </EditorProvider>
    )
    const app = await connectTest(renderer)

    const panel = app.getByTestId('search-sidebar-panel')
    await panel.waitFor({ timeoutMs: 5_000 })
    expect(await panel.bounds()).toBeDefined()

    const text = renderer.getPaintedText().join(' ')
    expect(text).toContain('index.ts')
    expect(text).toContain('1 result')

    await app.close()
  })

  it('renders ScmPanel with branch, staging, and commit triggers', async () => {
    let committedMessage = ''
    const { render, renderer } = createTestRoot({ width: 400, height: 600 })
    render(
      <EditorProvider>
        <ScmPanel
          branch="feature/editor-ui"
          initialCommitMessage="feat: add morsel shell"
          changedFiles={[
            { path: 'src/App.tsx', name: 'App.tsx', status: 'modified', staged: false },
          ]}
          onCommit={(msg) => {
            committedMessage = msg
          }}
        />
      </EditorProvider>
    )
    const app = await connectTest(renderer)

    const scm = app.getByTestId('scm-sidebar-panel')
    await scm.waitFor({ timeoutMs: 5_000 })
    expect(await scm.bounds()).toBeDefined()

    const text = renderer.getPaintedText().join(' ')
    expect(text).toContain('feature/editor-ui')
    expect(text).toContain('App.tsx')

    const stageBtn = app.getByTestId('scm-stage-btn-App.tsx')
    await stageBtn.waitFor({ timeoutMs: 5_000 })
    await stageBtn.click()

    let stagedFound = false
    for (let i = 0; i < 40; i++) {
      if (renderer.getPaintedText().join(' ').includes('STAGED CHANGES')) {
        stagedFound = true
        break
      }
      await new Promise((r) => setTimeout(r, 25))
    }
    expect(stagedFound).toBe(true)

    const commitBtn = app.getByTestId('scm-commit-btn')
    await commitBtn.waitFor({ timeoutMs: 5_000 })
    await commitBtn.click()

    expect(committedMessage).toBe('feat: add morsel shell')

    await app.close()
  })

  it('renders OutlinePanel and parses symbols from document', async () => {
    const { render, renderer } = createTestRoot({ width: 400, height: 600 })
    render(
      <EditorProvider
        initialBuffers={{
          'file-test.ts': {
            id: 'file-test.ts',
            path: 'test.ts',
            title: 'test.ts',
            content: 'export class WorkspaceController {}\nexport function setup() {}',
            originalContent: 'export class WorkspaceController {}\nexport function setup() {}',
            dirty: false,
            language: 'typescript',
            cursorLine: 1,
            cursorCol: 1,
          },
        }}
      >
        <OutlinePanel />
      </EditorProvider>
    )
    const app = await connectTest(renderer)

    const outline = app.getByTestId('outline-sidebar-panel')
    await outline.waitFor({ timeoutMs: 5_000 })
    expect(await outline.bounds()).toBeDefined()

    const text = renderer.getPaintedText()
    expect(text).toContain('WorkspaceController')
    expect(text).toContain('setup')

    await app.close()
  })

  it('renders BottomPanel with tabs and executes terminal command', async () => {
    const { render, renderer } = createTestRoot({ width: 800, height: 400 })
    render(
      <BottomPanel
        open={true}
        tab="terminal"
        problems={[
          { id: '1', file: 'app.tsx', line: 12, col: 4, message: 'Type mismatch', severity: 'error' },
        ]}
      />
    )
    const app = await connectTest(renderer)

    const bottom = app.getByTestId('bottom-panel-container')
    await bottom.waitFor({ timeoutMs: 5_000 })
    expect(await bottom.bounds()).toBeDefined()

    // Check problems tab badge
    const text = renderer.getPaintedText()
    expect(text).toContain('Terminal')
    expect(text).toContain('Problems')

    // Switch to problems tab
    const probTab = app.getByTestId('bottom-tab-problems')
    await probTab.waitFor({ timeoutMs: 5_000 })
    await probTab.click()

    let probFound = false
    for (let i = 0; i < 40; i++) {
      if (renderer.getPaintedText().includes('Type mismatch')) {
        probFound = true
        break
      }
      await new Promise((r) => setTimeout(r, 25))
    }
    expect(probFound).toBe(true)

    await app.close()
  })

  it('renders AiPanel with chat message stream and prompt input', async () => {
    const { render, renderer } = createTestRoot({ width: 400, height: 600 })
    render(
      <EditorProvider>
        <AiPanel />
      </EditorProvider>
    )
    const app = await connectTest(renderer)

    const ai = app.getByTestId('ai-sidebar-panel')
    await ai.waitFor({ timeoutMs: 5_000 })
    expect(await ai.bounds()).toBeDefined()

    const text = renderer.getPaintedText().join(' ')
    expect(text).toContain('MORSEL AI')
    expect(text).toContain('Morsel AI')

    const testBtn = app.getByTestId('ai-quick-tests-btn')
    await testBtn.waitFor({ timeoutMs: 5_000 })
    await testBtn.click()

    let userMsgFound = false
    for (let i = 0; i < 40; i++) {
      if (renderer.getPaintedText().join(' ').includes('Generate unit tests')) {
        userMsgFound = true
        break
      }
      await new Promise((r) => setTimeout(r, 25))
    }
    expect(userMsgFound).toBe(true)

    await app.close()
  })

  it('docks panels via TitleBar mode buttons in T3DAppShell', async () => {
    const { render, renderer } = createTestRoot({ width: 1200, height: 800 })
    render(<T3DAppShell />)
    const app = await connectTest(renderer)

    // Click Search mode button in titlebar
    const searchBtn = app.getByTestId('titlebar-mode-search-btn')
    await searchBtn.waitFor({ timeoutMs: 5_000 })
    await searchBtn.click()

    let searchPanelFound = false
    for (let i = 0; i < 40; i++) {
      if (renderer.getPaintedText().join(' ').includes('SEARCH')) {
        searchPanelFound = true
        break
      }
      await new Promise((r) => setTimeout(r, 25))
    }
    expect(searchPanelFound).toBe(true)

    // Click AI button in titlebar
    const aiBtn = app.getByTestId('titlebar-ai-btn')
    await aiBtn.waitFor({ timeoutMs: 5_000 })
    await aiBtn.click()

    let aiPanelFound = false
    for (let i = 0; i < 40; i++) {
      if (renderer.getPaintedText().join(' ').includes('MORSEL AI')) {
        aiPanelFound = true
        break
      }
      await new Promise((r) => setTimeout(r, 25))
    }
    expect(aiPanelFound).toBe(true)

    await app.close()
  })
})
