import React, { useState } from 'react'
import { Button } from '@gpuix/react'
import { Icon } from '../ui/Icon'

export interface ExtensionItem {
  id: string
  name: string
  description: string
  version: string
  publisher: string
  installed: boolean
  enabled: boolean
}

const DEFAULT_EXTENSIONS: ExtensionItem[] = [
  {
    id: 'morsel.typescript-lsp',
    name: 'TypeScript & JavaScript Language Features',
    description: 'Provides IntelliSense, syntax verification and symbol navigation for TS/JS',
    version: '1.2.0',
    publisher: 'Morsel',
    installed: true,
    enabled: true,
  },
  {
    id: 'morsel.rust-analyzer',
    name: 'Rust Analyzer',
    description: 'Rust language support and diagnostics',
    version: '0.8.4',
    publisher: 'Morsel',
    installed: true,
    enabled: true,
  },
  {
    id: 'morsel.theme-tokyo-night',
    name: 'Tokyo Night Theme',
    description: 'A clean, dark Visual Studio Code theme that celebrates downtown Tokyo',
    version: '1.0.1',
    publisher: 'enkia',
    installed: true,
    enabled: true,
  },
  {
    id: 'morsel.python',
    name: 'Python',
    description: 'Python language support, debugging and linting',
    version: '2026.4.0',
    publisher: 'Morsel',
    installed: false,
    enabled: false,
  },
  {
    id: 'morsel.copilot',
    name: 'Morsel AI Companion',
    description: 'Local and cloud AI code completion and multi-turn refactoring',
    version: '0.9.1',
    publisher: 'Morsel',
    installed: true,
    enabled: true,
  },
]

export function ExtensionsPanel() {
  const [query, setQuery] = useState('')
  const [extensions, setExtensions] = useState<ExtensionItem[]>(DEFAULT_EXTENSIONS)

  const filtered = extensions.filter(
    (e) =>
      e.name.toLowerCase().includes(query.toLowerCase()) ||
      e.description.toLowerCase().includes(query.toLowerCase()) ||
      e.publisher.toLowerCase().includes(query.toLowerCase())
  )

  const toggleInstall = (id: string) => {
    setExtensions((prev) =>
      prev.map((e) =>
        e.id === id ? { ...e, installed: !e.installed, enabled: !e.installed } : e
      )
    )
  }

  const toggleEnable = (id: string) => {
    setExtensions((prev) =>
      prev.map((e) => (e.id === id ? { ...e, enabled: !e.enabled } : e))
    )
  }

  return (
    <div
      testId="extensions-sidebar-panel"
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
          EXTENSIONS
        </text>
      </div>

      {/* Search Input Box */}
      <div
        style={{
          display: 'flex',
          flexDirection: 'row',
          alignItems: 'center',
          backgroundColor: '#141416',
          borderRadius: 4,
          borderWidth: 1,
          borderColor: '#27272a',
          margin: 10,
          paddingLeft: 8,
          paddingRight: 8,
          height: 26,
          gap: 6,
        }}
      >
        <Icon name="search" size={13} color="#71717a" />
        <input
          testId="extensions-search-input"
          value={query}
          onChange={(e: any) => setQuery(e.target.value)}
          placeholder="Search Extensions in Marketplace"
          style={{
            flexGrow: 1,
            backgroundColor: 'transparent',
            borderWidth: 0,
            color: '#f4f4f5',
            fontSize: 12,
          }}
        />
      </div>

      {/* Extensions List */}
      <div
        style={{
          display: 'flex',
          flexDirection: 'column',
          flexGrow: 1,
          overflowY: 'auto',
          paddingLeft: 8,
          paddingRight: 8,
          gap: 6,
        }}
      >
        {filtered.map((item) => (
          <div
            key={item.id}
            testId={`extension-item-${item.id}`}
            style={{
              display: 'flex',
              flexDirection: 'column',
              backgroundColor: '#1c1c20',
              borderRadius: 6,
              borderWidth: 1,
              borderColor: '#27272a',
              padding: 10,
              gap: 4,
            }}
          >
            <div
              style={{
                display: 'flex',
                flexDirection: 'row',
                alignItems: 'center',
                justifyContent: 'space-between',
              }}
            >
              <text style={{ fontSize: 12, fontWeight: 'bold', color: '#f4f4f5' }}>
                {item.name}
              </text>
              <text style={{ fontSize: 10, color: '#71717a' }}>
                v{item.version}
              </text>
            </div>

            <text
              style={{
                fontSize: 11,
                color: '#a1a1aa',
                lineHeight: 14,
                display: '-webkit-box',
                overflow: 'hidden',
              }}
            >
              {item.description}
            </text>

            <div
              style={{
                display: 'flex',
                flexDirection: 'row',
                alignItems: 'center',
                justifyContent: 'space-between',
                marginTop: 4,
              }}
            >
              <text style={{ fontSize: 10, color: '#71717a' }}>
                {item.publisher}
              </text>

              <div style={{ display: 'flex', flexDirection: 'row', gap: 6 }}>
                {item.installed ? (
                  <>
                    <Button
                      testId={`extension-toggle-btn-${item.id}`}
                      onClick={() => toggleEnable(item.id)}
                      style={{
                        paddingLeft: 8,
                        paddingRight: 8,
                        height: 20,
                        borderRadius: 3,
                        backgroundColor: '#27272a',
                        cursor: 'pointer',
                      }}
                    >
                      <text style={{ fontSize: 10, color: item.enabled ? '#10b981' : '#71717a' }}>
                        {item.enabled ? 'Enabled' : 'Disabled'}
                      </text>
                    </Button>
                    <Button
                      testId={`extension-uninstall-btn-${item.id}`}
                      onClick={() => toggleInstall(item.id)}
                      style={{
                        paddingLeft: 8,
                        paddingRight: 8,
                        height: 20,
                        borderRadius: 3,
                        backgroundColor: '#27272a',
                        cursor: 'pointer',
                      }}
                    >
                      <text style={{ fontSize: 10, color: '#ef4444' }}>Uninstall</text>
                    </Button>
                  </>
                ) : (
                  <Button
                    testId={`extension-install-btn-${item.id}`}
                    onClick={() => toggleInstall(item.id)}
                    style={{
                      paddingLeft: 10,
                      paddingRight: 10,
                      height: 20,
                      borderRadius: 3,
                      backgroundColor: '#e2795b',
                      cursor: 'pointer',
                    }}
                  >
                    <text style={{ fontSize: 10, fontWeight: 'bold', color: '#ffffff' }}>Install</text>
                  </Button>
                )}
              </div>
            </div>
          </div>
        ))}
      </div>
    </div>
  )
}
