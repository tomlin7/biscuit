import React, { useState } from 'react'
import { Button } from '@gpuix/react'
import { Icon } from '../ui/Icon'

export type BottomPanelTab = 'terminal' | 'problems' | 'logs' | 'processes'

export interface ProblemItem {
  id: string
  file: string
  line: number
  col: number
  message: string
  severity: 'error' | 'warning' | 'info'
}

export interface BottomPanelProps {
  open: boolean
  tab?: BottomPanelTab
  height?: number
  problems?: ProblemItem[]
  onTabChange?: (tab: BottomPanelTab) => void
  onClose?: () => void
  onToggleMaximize?: () => void
  isMaximized?: boolean
}

interface CommandLog {
  id: string
  cmd: string
  output: string[]
  time: string
}

export function BottomPanel({
  open,
  tab = 'terminal',
  height = 220,
  problems = [],
  onTabChange,
  onClose,
  onToggleMaximize,
  isMaximized = false,
}: BottomPanelProps) {
  const [activeTab, setActiveTab] = useState<BottomPanelTab>(tab)
  const [terminalInput, setTerminalInput] = useState('')
  const [commandHistory, setCommandHistory] = useState<CommandLog[]>([
    {
      id: 'init',
      cmd: 'morsel --version',
      output: ['Morsel Code Editor v0.1.0 [GPUIX Native]', 'Ready for workspace commands.'],
      time: '12:00:00',
    },
  ])
  const [logs, setLogs] = useState<string[]>([
    '[info] Workspace initialized',
    '[info] GPUIX acceleration active',
    '[info] Language server ready',
  ])

  if (!open) return null

  const currentTab = onTabChange ? tab : activeTab

  const handleTabClick = (t: BottomPanelTab) => {
    setActiveTab(t)
    onTabChange?.(t)
  }

  const handleRunCommand = () => {
    if (!terminalInput.trim()) return
    const cmd = terminalInput.trim()
    const now = new Date().toLocaleTimeString()
    let out = [`$ ${cmd}`]

    if (cmd === 'clear') {
      setCommandHistory([])
      setTerminalInput('')
      return
    } else if (cmd === 'help') {
      out = [
        'Available built-in commands:',
        '  clear     - clear terminal buffer',
        '  help      - show this help message',
        '  git status - simulate git status',
        '  bun test  - run test runner',
      ]
    } else if (cmd.startsWith('git status')) {
      out = ['On branch main', 'Your branch is up to date with origin/main.']
    } else if (cmd.startsWith('bun test')) {
      out = ['Running vitest test suite...', 'All test files passed.']
    } else {
      out = [`Executed: ${cmd}`, 'Done.']
    }

    setCommandHistory((prev) => [
      ...prev,
      { id: String(Date.now()), cmd, output: out, time: now },
    ])
    setTerminalInput('')
  }

  const errorCount = problems.filter((p) => p.severity === 'error').length
  const warnCount = problems.filter((p) => p.severity === 'warning').length

  return (
    <div
      testId="bottom-panel-container"
      style={{
        display: 'flex',
        flexDirection: 'column',
        width: '100%',
        height,
        backgroundColor: '#141416',
        borderTopWidth: 1,
        borderColor: '#27272a',
        overflow: 'hidden',
        userSelect: 'none',
      }}
    >
      {/* Header Tabs & Controls */}
      <div
        style={{
          display: 'flex',
          flexDirection: 'row',
          alignItems: 'center',
          justifyContent: 'space-between',
          height: 30,
          backgroundColor: '#18181b',
          borderBottomWidth: 1,
          borderColor: '#27272a',
          paddingLeft: 8,
          paddingRight: 8,
        }}
      >
        {/* Tab Buttons */}
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 4 }}>
          <Button
            testId="bottom-tab-terminal"
            onClick={() => handleTabClick('terminal')}
            style={{
              paddingLeft: 10,
              paddingRight: 10,
              height: 24,
              borderRadius: 4,
              backgroundColor: currentTab === 'terminal' ? '#27272a' : 'transparent',
              cursor: 'pointer',
            }}
          >
            <text
              style={{
                fontSize: 11,
                fontWeight: currentTab === 'terminal' ? 'bold' : 'normal',
                color: currentTab === 'terminal' ? '#f4f4f5' : '#a1a1aa',
              }}
            >
              Terminal
            </text>
          </Button>

          <Button
            testId="bottom-tab-problems"
            onClick={() => handleTabClick('problems')}
            style={{
              display: 'flex',
              flexDirection: 'row',
              alignItems: 'center',
              gap: 4,
              paddingLeft: 10,
              paddingRight: 10,
              height: 24,
              borderRadius: 4,
              backgroundColor: currentTab === 'problems' ? '#27272a' : 'transparent',
              cursor: 'pointer',
            }}
          >
            <text
              style={{
                fontSize: 11,
                fontWeight: currentTab === 'problems' ? 'bold' : 'normal',
                color: currentTab === 'problems' ? '#f4f4f5' : '#a1a1aa',
              }}
            >
              Problems
            </text>
            {problems.length > 0 && (
              <div
                style={{
                  backgroundColor: errorCount > 0 ? '#ef4444' : '#eab308',
                  borderRadius: 8,
                  paddingLeft: 5,
                  paddingRight: 5,
                  height: 14,
                  display: 'flex',
                  alignItems: 'center',
                  justifyContent: 'center',
                }}
              >
                <text style={{ fontSize: 9, fontWeight: 'bold', color: '#ffffff' }}>
                  {problems.length}
                </text>
              </div>
            )}
          </Button>

          <Button
            testId="bottom-tab-logs"
            onClick={() => handleTabClick('logs')}
            style={{
              paddingLeft: 10,
              paddingRight: 10,
              height: 24,
              borderRadius: 4,
              backgroundColor: currentTab === 'logs' ? '#27272a' : 'transparent',
              cursor: 'pointer',
            }}
          >
            <text
              style={{
                fontSize: 11,
                fontWeight: currentTab === 'logs' ? 'bold' : 'normal',
                color: currentTab === 'logs' ? '#f4f4f5' : '#a1a1aa',
              }}
            >
              Output & Logs
            </text>
          </Button>

          <Button
            testId="bottom-tab-processes"
            onClick={() => handleTabClick('processes')}
            style={{
              paddingLeft: 10,
              paddingRight: 10,
              height: 24,
              borderRadius: 4,
              backgroundColor: currentTab === 'processes' ? '#27272a' : 'transparent',
              cursor: 'pointer',
            }}
          >
            <text
              style={{
                fontSize: 11,
                fontWeight: currentTab === 'processes' ? 'bold' : 'normal',
                color: currentTab === 'processes' ? '#f4f4f5' : '#a1a1aa',
              }}
            >
              Processes
            </text>
          </Button>
        </div>

        {/* Panel Actions: Maximize & Close */}
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 4 }}>
          {onToggleMaximize && (
            <Button
              testId="bottom-panel-maximize-btn"
              onClick={onToggleMaximize}
              style={{ padding: 4, cursor: 'pointer' }}
            >
              <Icon
                name={isMaximized ? 'restore' : 'maximize'}
                size={12}
                color="#a1a1aa"
              />
            </Button>
          )}
          {onClose && (
            <Button
              testId="bottom-panel-close-btn"
              onClick={onClose}
              style={{ padding: 4, cursor: 'pointer' }}
            >
              <Icon name="close" size={12} color="#a1a1aa" />
            </Button>
          )}
        </div>
      </div>

      {/* Tab Contents */}
      <div
        style={{
          display: 'flex',
          flexDirection: 'column',
          flexGrow: 1,
          overflow: 'hidden',
          backgroundColor: '#121214',
        }}
      >
        {/* 1. Terminal View */}
        {currentTab === 'terminal' && (
          <div
            testId="bottom-content-terminal"
            style={{
              display: 'flex',
              flexDirection: 'column',
              flexGrow: 1,
              padding: 8,
              fontFamily: 'monospace',
            }}
          >
            <div
              style={{
                display: 'flex',
                flexDirection: 'column',
                flexGrow: 1,
                overflowY: 'auto',
                gap: 4,
              }}
            >
              {commandHistory.map((item) => (
                <div key={item.id} style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
                  <div style={{ display: 'flex', flexDirection: 'row', gap: 6 }}>
                    <text style={{ fontSize: 11, color: '#e2795b' }}>$</text>
                    <text style={{ fontSize: 11, color: '#f4f4f5' }}>{item.cmd}</text>
                  </div>
                  {item.output.map((line, lidx) => (
                    <text
                      key={`${item.id}-${lidx}`}
                      style={{ fontSize: 11, color: '#a1a1aa', paddingLeft: 12 }}
                    >
                      {line}
                    </text>
                  ))}
                </div>
              ))}
            </div>

            {/* Terminal Input Bar */}
            <div
              style={{
                display: 'flex',
                flexDirection: 'row',
                alignItems: 'center',
                gap: 6,
                paddingTop: 6,
                borderTopWidth: 1,
                borderColor: '#202024',
              }}
            >
              <text style={{ fontSize: 11, color: '#e2795b' }}>$</text>
              <input
                testId="terminal-input-field"
                value={terminalInput}
                onChange={(e: any) => setTerminalInput(e.target.value)}
                onKeyDown={(e: any) => {
                  if (e.key === 'Enter') handleRunCommand()
                }}
                placeholder="Type command and press Enter..."
                style={{
                  flexGrow: 1,
                  backgroundColor: 'transparent',
                  borderWidth: 0,
                  color: '#f4f4f5',
                  fontSize: 11,
                  fontFamily: 'monospace',
                }}
              />
            </div>
          </div>
        )}

        {/* 2. Problems View */}
        {currentTab === 'problems' && (
          <div
            testId="bottom-content-problems"
            style={{
              display: 'flex',
              flexDirection: 'column',
              flexGrow: 1,
              padding: 8,
              overflowY: 'auto',
            }}
          >
            {problems.length === 0 ? (
              <div style={{ padding: 16, alignItems: 'center', justifyContent: 'center' }}>
                <text style={{ fontSize: 11, color: '#71717a' }}>No problems have been detected in the workspace.</text>
              </div>
            ) : (
              problems.map((p) => {
                const isErr = p.severity === 'error'
                return (
                  <div
                    key={p.id}
                    testId={`problem-item-${p.id}`}
                    style={{
                      display: 'flex',
                      flexDirection: 'row',
                      alignItems: 'center',
                      gap: 8,
                      padding: 4,
                      borderBottomWidth: 1,
                      borderColor: '#1f1f23',
                    }}
                  >
                    <text style={{ fontSize: 11, color: isErr ? '#ef4444' : '#eab308' }}>
                      {isErr ? '✕' : '⚠'}
                    </text>
                    <text style={{ fontSize: 11, color: '#f4f4f5', flexGrow: 1 }}>
                      {p.message}
                    </text>
                    <text style={{ fontSize: 10, color: '#71717a' }}>
                      {p.file}:{p.line}:{p.col}
                    </text>
                  </div>
                )
              })
            )}
          </div>
        )}

        {/* 3. Logs View */}
        {currentTab === 'logs' && (
          <div
            testId="bottom-content-logs"
            style={{
              display: 'flex',
              flexDirection: 'column',
              flexGrow: 1,
              padding: 8,
              overflowY: 'auto',
              gap: 4,
            }}
          >
            {logs.map((log, idx) => (
              <text key={idx} style={{ fontSize: 11, color: '#a1a1aa', fontFamily: 'monospace' }}>
                {log}
              </text>
            ))}
          </div>
        )}

        {/* 4. Processes View */}
        {currentTab === 'processes' && (
          <div
            testId="bottom-content-processes"
            style={{
              display: 'flex',
              flexDirection: 'column',
              flexGrow: 1,
              padding: 8,
              overflowY: 'auto',
              gap: 6,
            }}
          >
            <div
              style={{
                display: 'flex',
                flexDirection: 'row',
                alignItems: 'center',
                justifyContent: 'space-between',
                padding: 6,
                backgroundColor: '#18181b',
                borderRadius: 4,
              }}
            >
              <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 6 }}>
                <div style={{ width: 6, height: 6, borderRadius: 3, backgroundColor: '#10b981' }} />
                <text style={{ fontSize: 11, color: '#f4f4f5' }}>morsel-gpuix-engine</text>
              </div>
              <text style={{ fontSize: 10, color: '#71717a' }}>PID: 12480</text>
            </div>
          </div>
        )}
      </div>
    </div>
  )
}
