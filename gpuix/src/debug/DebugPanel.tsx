import React, { useState } from 'react'
import { Button } from '@gpuix/react'
import { Icon } from '../ui/Icon'
import { useEditor } from '../editor'

export interface Breakpoint {
  id: string
  file: string
  line: number
  enabled: boolean
}

export interface DebugPanelProps {
  onStartDebug?: () => void
  onStopDebug?: () => void
}

export function DebugPanel({ onStartDebug, onStopDebug }: DebugPanelProps) {
  const [isRunning, setIsRunning] = useState(false)
  const [breakpoints, setBreakpoints] = useState<Breakpoint[]>([])
  const { activeBufferId, buffers } = useEditor()
  const activeBuffer = activeBufferId ? buffers[activeBufferId] : undefined

  const toggleRun = () => {
    if (isRunning) {
      setIsRunning(false)
      onStopDebug?.()
    } else {
      setIsRunning(true)
      onStartDebug?.()
    }
  }

  const addCurrentBreakpoint = () => {
    if (!activeBuffer) return
    const line = activeBuffer.cursorLine || 1
    const newBp: Breakpoint = {
      id: `${activeBuffer.path}:${line}`,
      file: activeBuffer.title || activeBuffer.path,
      line,
      enabled: true,
    }
    setBreakpoints((prev) => [...prev.filter((b) => b.id !== newBp.id), newBp])
  }

  const toggleBreakpoint = (id: string) => {
    setBreakpoints((prev) =>
      prev.map((b) => (b.id === id ? { ...b, enabled: !b.enabled } : b))
    )
  }

  const removeBreakpoint = (id: string) => {
    setBreakpoints((prev) => prev.filter((b) => b.id !== id))
  }

  return (
    <div
      testId="debug-sidebar-panel"
      style={{
        display: 'flex',
        flexDirection: 'column',
        width: '100%',
        height: '100%',
        backgroundColor: '#18181b',
        color: '#f4f4f5',
        overflow: 'hidden',
        userSelect: 'none',
      }}
    >
      {/* Panel Header */}
      <div
        style={{
          display: 'flex',
          flexDirection: 'row',
          alignItems: 'center',
          justifyContent: 'space-between',
          paddingLeft: 12,
          paddingRight: 12,
          height: 32,
          borderBottomWidth: 1,
          borderColor: '#27272a',
        }}
      >
        <text style={{ fontSize: 11, fontWeight: 'bold', color: '#a1a1aa' }}>
          RUN AND DEBUG
        </text>
      </div>

      {/* Debug Controls Top Bar */}
      <div
        style={{
          display: 'flex',
          flexDirection: 'column',
          padding: 10,
          gap: 8,
          borderBottomWidth: 1,
          borderColor: '#27272a',
        }}
      >
        <Button
          testId="debug-start-btn"
          onClick={toggleRun}
          style={{
            display: 'flex',
            flexDirection: 'row',
            alignItems: 'center',
            justifyContent: 'center',
            gap: 6,
            height: 28,
            backgroundColor: isRunning ? '#ef4444' : '#e2795b',
            borderRadius: 4,
            cursor: 'pointer',
            hover: { backgroundColor: isRunning ? '#dc2626' : '#ea580c' },
          }}
        >
          <Icon name={isRunning ? 'close' : 'play'} size={12} color="#ffffff" />
          <text style={{ fontSize: 12, fontWeight: '500', color: '#ffffff' }}>
            {isRunning ? 'Stop Debugging' : 'Start Debugging'}
          </text>
        </Button>
      </div>

      {/* Breakpoints Section */}
      <div
        style={{
          display: 'flex',
          flexDirection: 'column',
          flexGrow: 1,
          overflowY: 'auto',
          paddingTop: 6,
        }}
      >
        <div
          style={{
            display: 'flex',
            flexDirection: 'row',
            alignItems: 'center',
            justifyContent: 'space-between',
            paddingLeft: 12,
            paddingRight: 12,
            height: 24,
          }}
        >
          <text style={{ fontSize: 11, fontWeight: 'bold', color: '#a1a1aa' }}>
            BREAKPOINTS ({breakpoints.length})
          </text>
          <Button
            testId="debug-add-bp-btn"
            onClick={addCurrentBreakpoint}
            disabled={!activeBuffer}
            style={{
              padding: 2,
              cursor: activeBuffer ? 'pointer' : 'default',
            }}
          >
            <Icon name="plus" size={12} color={activeBuffer ? '#e2795b' : '#52525b'} />
          </Button>
        </div>

        {breakpoints.length === 0 ? (
          <div style={{ padding: 16, alignItems: 'center', justifyContent: 'center' }}>
            <text style={{ fontSize: 11, color: '#71717a' }}>No breakpoints set.</text>
          </div>
        ) : (
          breakpoints.map((bp) => (
            <div
              key={bp.id}
              testId={`debug-bp-${bp.id}`}
              style={{
                display: 'flex',
                flexDirection: 'row',
                alignItems: 'center',
                paddingLeft: 16,
                paddingRight: 12,
                height: 24,
                gap: 8,
                cursor: 'pointer',
                hover: { backgroundColor: '#202024' },
              }}
            >
              <div
                onClick={() => toggleBreakpoint(bp.id)}
                style={{
                  width: 10,
                  height: 10,
                  borderRadius: 5,
                  backgroundColor: bp.enabled ? '#ef4444' : '#52525b',
                }}
              />
              <text style={{ fontSize: 12, color: bp.enabled ? '#f4f4f5' : '#71717a', flexGrow: 1 }}>
                {bp.file}:{bp.line}
              </text>
              <Button
                testId={`debug-remove-bp-${bp.id}`}
                onClick={() => removeBreakpoint(bp.id)}
                style={{ padding: 2, cursor: 'pointer' }}
              >
                <Icon name="close" size={11} color="#71717a" />
              </Button>
            </div>
          ))
        )}
      </div>
    </div>
  )
}
