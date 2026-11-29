import React from 'react'
import { Button } from '@gpuix/react'
import { Icon } from '../ui/Icon'
import { EditorBufferView } from '../editor/EditorBufferView'
import { WelcomeView } from '../editor/WelcomeView'
import { useEditor } from '../editor'

export interface EditorAreaProps {
  onNewFile?: () => void
  onOpenFolder?: () => void
  onQuickOpen?: () => void
  onCommandPalette?: () => void
  onOpenSettings?: () => void
  onSplitRight?: () => void
  onSplitDown?: () => void
}

export function EditorArea({
  onNewFile,
  onOpenFolder,
  onQuickOpen,
  onCommandPalette,
  onOpenSettings,
  onSplitRight,
  onSplitDown,
}: EditorAreaProps) {
  const { buffers, activeBufferId, setActiveBufferId, closeBuffer } = useEditor()

  const openBufferList = Object.values(buffers)
  const activeBuffer = activeBufferId ? buffers[activeBufferId] : undefined

  return (
    <div
      testId="editor-area-container"
      style={{
        display: 'flex',
        flexDirection: 'column',
        flexGrow: 1,
        width: '100%',
        height: '100%',
        backgroundColor: '#18181b',
        overflow: 'hidden',
      }}
    >
      {/* Tabs Header Bar */}
      <div
        style={{
          display: 'flex',
          flexDirection: 'row',
          alignItems: 'center',
          justifyContent: 'space-between',
          height: 34,
          backgroundColor: '#141416',
          borderBottomWidth: 1,
          borderColor: '#27272a',
          paddingLeft: 4,
          paddingRight: 8,
          overflowX: 'auto',
          userSelect: 'none',
        }}
      >
        {/* Open Buffer Tabs */}
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 2 }}>
          {openBufferList.map((buf) => {
            const isActive = buf.id === activeBufferId
            return (
              <div
                key={buf.id}
                testId={`editor-tab-${buf.id}`}
                onClick={() => setActiveBufferId(buf.id)}
                style={{
                  display: 'flex',
                  flexDirection: 'row',
                  alignItems: 'center',
                  gap: 6,
                  height: 30,
                  paddingLeft: 10,
                  paddingRight: 8,
                  backgroundColor: isActive ? '#1e1e24' : '#161618',
                  borderTopWidth: isActive ? 2 : 0,
                  borderColor: '#e2795b',
                  borderRadius: 4,
                  cursor: 'pointer',
                  hover: { backgroundColor: '#202026' },
                }}
              >
                <text
                  style={{
                    fontSize: 12,
                    fontWeight: isActive ? '500' : 'normal',
                    color: isActive ? '#f4f4f5' : '#a1a1aa',
                  }}
                >
                  {buf.title || 'Untitled'}
                </text>

                {/* Dirty indicator dot */}
                {buf.dirty && (
                  <div
                    testId={`editor-tab-dirty-${buf.id}`}
                    style={{
                      width: 6,
                      height: 6,
                      borderRadius: 3,
                      backgroundColor: '#e2795b',
                    }}
                  />
                )}

                {/* Close Tab Button */}
                <Button
                  testId={`editor-tab-close-${buf.id}`}
                  onClick={(e: any) => {
                    e?.stopPropagation?.()
                    void closeBuffer(buf.id)
                  }}
                  style={{
                    padding: 2,
                    borderRadius: 2,
                    backgroundColor: 'transparent',
                    cursor: 'pointer',
                    hover: { backgroundColor: '#27272a' },
                  }}
                >
                  <Icon name="close" size={10} color="#71717a" />
                </Button>
              </div>
            )
          })}
        </div>

        {/* Tab Actions: Split Editor & New Tab */}
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 4 }}>
          {onSplitRight && (
            <Button
              testId="editor-split-right-btn"
              onClick={onSplitRight}
              style={{
                padding: 4,
                borderRadius: 4,
                backgroundColor: 'transparent',
                cursor: 'pointer',
                hover: { backgroundColor: '#27272a' },
              }}
            >
              <Icon name="panelRight" size={13} color="#a1a1aa" />
            </Button>
          )}

          {onNewFile && (
            <Button
              testId="editor-new-tab-btn"
              onClick={onNewFile}
              style={{
                padding: 4,
                borderRadius: 4,
                backgroundColor: 'transparent',
                cursor: 'pointer',
                hover: { backgroundColor: '#27272a' },
              }}
            >
              <Icon name="plus" size={13} color="#a1a1aa" />
            </Button>
          )}
        </div>
      </div>

      {/* Breadcrumbs header for active file */}
      {activeBuffer && (
        <div
          style={{
            display: 'flex',
            flexDirection: 'row',
            alignItems: 'center',
            height: 22,
            backgroundColor: '#161618',
            borderBottomWidth: 1,
            borderColor: '#222226',
            paddingLeft: 12,
            paddingRight: 12,
            gap: 4,
            userSelect: 'none',
          }}
        >
          <Icon name="folder" size={11} color="#71717a" />
          <text style={{ fontSize: 11, color: '#71717a' }}>
            {activeBuffer.path}
          </text>
        </div>
      )}

      {/* Editor Body or Welcome Screen */}
      <div
        style={{
          display: 'flex',
          flexDirection: 'column',
          flexGrow: 1,
          width: '100%',
          height: '100%',
          overflow: 'hidden',
        }}
      >
        {activeBuffer ? (
          <EditorBufferView bufferId={activeBuffer.id} path={activeBuffer.path} />
        ) : (
          <WelcomeView
            onNewFile={onNewFile}
            onOpenFolder={onOpenFolder}
            onQuickOpen={onQuickOpen}
            onCommandPalette={onCommandPalette}
            onOpenSettings={onOpenSettings}
          />
        )}
      </div>
    </div>
  )
}
