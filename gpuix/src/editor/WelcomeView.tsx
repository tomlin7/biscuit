import React from 'react'
import { Button } from '@gpuix/react'
import { Icon } from '../ui/Icon'

export interface WelcomeViewProps {
  onNewFile?: () => void
  onOpenFolder?: () => void
  onQuickOpen?: () => void
  onCommandPalette?: () => void
  onOpenSettings?: () => void
}

export function WelcomeView({
  onNewFile,
  onOpenFolder,
  onQuickOpen,
  onCommandPalette,
  onOpenSettings,
}: WelcomeViewProps) {
  return (
    <div
      testId="editor-welcome-view"
      style={{
        display: 'flex',
        flexDirection: 'column',
        alignItems: 'center',
        justifyContent: 'center',
        width: '100%',
        height: '100%',
        backgroundColor: '#141416',
        color: '#f4f4f5',
        padding: 32,
        userSelect: 'none',
        overflowY: 'auto',
      }}
    >
      <div
        style={{
          display: 'flex',
          flexDirection: 'column',
          alignItems: 'center',
          maxWidth: 480,
          width: '100%',
          gap: 20,
        }}
      >
        {/* Header Branding */}
        <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 6 }}>
          <div
            style={{
              width: 48,
              height: 48,
              borderRadius: 12,
              backgroundColor: '#e2795b22',
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'center',
              marginBottom: 4,
            }}
          >
            <Icon name="zap" size={26} color="#e2795b" />
          </div>
          <text style={{ fontSize: 20, fontWeight: 'bold', color: '#f4f4f5' }}>
            Morsel
          </text>
          <text style={{ fontSize: 12, color: '#71717a' }}>
            GPU-Accelerated Code Editor · Powered by GPUIX
          </text>
        </div>

        {/* Start Actions Section */}
        <div
          style={{
            display: 'flex',
            flexDirection: 'column',
            width: '100%',
            backgroundColor: '#18181b',
            borderRadius: 8,
            borderWidth: 1,
            borderColor: '#27272a',
            padding: 12,
            gap: 6,
          }}
        >
          <text style={{ fontSize: 11, fontWeight: 'bold', color: '#a1a1aa', marginBottom: 4 }}>
            START
          </text>

          <Button
            testId="welcome-new-file-btn"
            onClick={onNewFile}
            style={{
              display: 'flex',
              flexDirection: 'row',
              alignItems: 'center',
              gap: 10,
              paddingLeft: 10,
              paddingRight: 10,
              height: 32,
              borderRadius: 6,
              backgroundColor: '#1f1f23',
              cursor: 'pointer',
              hover: { backgroundColor: '#27272a' },
            }}
          >
            <Icon name="plus" size={14} color="#e2795b" />
            <text style={{ fontSize: 12, color: '#f4f4f5', flexGrow: 1 }}>
              New Untitled File
            </text>
            <text style={{ fontSize: 10, color: '#71717a' }}>Ctrl+N</text>
          </Button>

          <Button
            testId="welcome-open-folder-btn"
            onClick={onOpenFolder}
            style={{
              display: 'flex',
              flexDirection: 'row',
              alignItems: 'center',
              gap: 10,
              paddingLeft: 10,
              paddingRight: 10,
              height: 32,
              borderRadius: 6,
              backgroundColor: '#1f1f23',
              cursor: 'pointer',
              hover: { backgroundColor: '#27272a' },
            }}
          >
            <Icon name="folder" size={14} color="#e2795b" />
            <text style={{ fontSize: 12, color: '#f4f4f5', flexGrow: 1 }}>
              Open Folder...
            </text>
            <text style={{ fontSize: 10, color: '#71717a' }}>Ctrl+O</text>
          </Button>

          <Button
            testId="welcome-quick-open-btn"
            onClick={onQuickOpen}
            style={{
              display: 'flex',
              flexDirection: 'row',
              alignItems: 'center',
              gap: 10,
              paddingLeft: 10,
              paddingRight: 10,
              height: 32,
              borderRadius: 6,
              backgroundColor: '#1f1f23',
              cursor: 'pointer',
              hover: { backgroundColor: '#27272a' },
            }}
          >
            <Icon name="search" size={14} color="#e2795b" />
            <text style={{ fontSize: 12, color: '#f4f4f5', flexGrow: 1 }}>
              Quick Open File...
            </text>
            <text style={{ fontSize: 10, color: '#71717a' }}>Ctrl+P</text>
          </Button>

          <Button
            testId="welcome-command-palette-btn"
            onClick={onCommandPalette}
            style={{
              display: 'flex',
              flexDirection: 'row',
              alignItems: 'center',
              gap: 10,
              paddingLeft: 10,
              paddingRight: 10,
              height: 32,
              borderRadius: 6,
              backgroundColor: '#1f1f23',
              cursor: 'pointer',
              hover: { backgroundColor: '#27272a' },
            }}
          >
            <Icon name="zap" size={14} color="#e2795b" />
            <text style={{ fontSize: 12, color: '#f4f4f5', flexGrow: 1 }}>
              Command Palette...
            </text>
            <text style={{ fontSize: 10, color: '#71717a' }}>Ctrl+Shift+P</text>
          </Button>
        </div>

        {/* Shortcuts Section */}
        <div
          style={{
            display: 'flex',
            flexDirection: 'row',
            justifyContent: 'space-between',
            width: '100%',
            paddingLeft: 4,
            paddingRight: 4,
          }}
        >
          <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
            <text style={{ fontSize: 11, color: '#71717a' }}>Save Active File</text>
            <text style={{ fontSize: 11, color: '#71717a' }}>Close Active Tab</text>
          </div>
          <div style={{ display: 'flex', flexDirection: 'column', gap: 4, alignItems: 'flex-end' }}>
            <text style={{ fontSize: 11, color: '#a1a1aa' }}>Ctrl+S</text>
            <text style={{ fontSize: 11, color: '#a1a1aa' }}>Ctrl+W</text>
          </div>
        </div>
      </div>
    </div>
  )
}
