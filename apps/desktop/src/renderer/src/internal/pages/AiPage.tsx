import { LayoutGrid, Plus, TriangleAlert, X } from 'lucide-react'
import { useCallback, useEffect, useState, type ReactNode } from 'react'
import { Button, IconButton, Input, Notice, Select, Switch } from '@scbrowser/ui'
import { HOSTED_PROVIDER_ID, MAX_MEMORY_CHARS, SKILL_GALLERY, type MemoryNote, isInsecureEndpoint, PROVIDER_PRESETS, type AiState, type ProviderProtocol, type Skill } from '@scbrowser/shared'
import { api } from '../api'

const CUSTOM = 'custom'
const numberFormat = new Intl.NumberFormat()

const formatUsd = (amount: number) =>
  amount > 0 && amount < 0.01 ? 'under $0.01' : amount.toLocaleString(undefined, { style: 'currency', currency: 'USD' })

function Field({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <label className="flex flex-col gap-1">
      <span className="text-xs font-medium text-text-muted">{label}</span>
      {children}
      {hint && <span className="text-xs text-text-faint">{hint}</span>}
    </label>
  )
}

/** Notes for the assistant: written here or with /remember, and sent with each message while on. */
function MemoryEditor() {
  const [notes, setNotes] = useState<MemoryNote[]>([])
  const [on, setOn] = useState(true)
  const [suggest, setSuggest] = useState(true)
  const [draft, setDraft] = useState('')
  const load = () => void api().invoke('memory:list').then(setNotes)
  useEffect(() => {
    load()
    void api().invoke('settings:get').then((settings) => {
      setOn(settings.aiMemory)
      setSuggest(settings.memorySuggestions)
    })
  }, [])
  const add = () => {
    if (!draft.trim()) return
    void api().invoke('memory:add', draft).then(load)
    setDraft('')
  }
  return (
    <section aria-label="Memory" className="flex flex-col gap-1.5">
      {/* The title above its box, as Settings has them. */}
      <div className="flex items-end justify-between gap-4 px-1">
        <div className="min-w-0">
          <h2 className="text-sm font-medium">Memory</h2>
          <p className="text-xs text-text-faint">Notes the assistant is told with every message. Type /remember in the assistant to add one. It never keeps anything without your click.</p>
        </div>
        <Switch
          label="Use memory"
          checked={on}
          onChange={(aiMemory) => {
            setOn(aiMemory)
            void api().invoke('settings:set', { aiMemory })
          }}
        />
      </div>
      <div className="flex flex-col gap-3 rounded-lg p-3 shadow-1">
      {on && (
        <label className="flex items-center justify-between gap-4 text-sm">
          <span className="min-w-0">
            Suggest things to remember
            <span className="block text-xs text-text-faint">When you mention a lasting preference, a reply may offer to remember it, with a Remember button.</span>
          </span>
          <Switch
            label="Suggest things to remember"
            checked={suggest}
            onChange={(memorySuggestions) => {
              setSuggest(memorySuggestions)
              void api().invoke('settings:set', { memorySuggestions })
            }}
          />
        </label>
      )}
      <form
        className="flex gap-2"
        onSubmit={(e) => {
          e.preventDefault()
          add()
        }}
      >
        <Input aria-label="New note" className="min-w-0 flex-1" maxLength={MAX_MEMORY_CHARS} placeholder="I prefer short answers" value={draft} onChange={(e) => setDraft(e.target.value)} />
        <Button type="submit" disabled={!draft.trim()}>
          Add
        </Button>
      </form>
      {notes.length > 0 && (
        <ul aria-label="Notes" className="flex flex-col">
          {notes.map((note) => (
            <li key={note.id} className="flex items-center gap-1">
              <Input aria-label="Note" className="min-w-0 flex-1 border-transparent bg-transparent" maxLength={MAX_MEMORY_CHARS} defaultValue={note.text} onBlur={(e) => e.target.value.trim() && e.target.value !== note.text && void api().invoke('memory:update', note.id, e.target.value).then(load)} />
              <IconButton size="sm" label="Remove note" onClick={() => void api().invoke('memory:remove', note.id).then(load)}>
                <X size={13} strokeWidth={1.75} />
              </IconButton>
            </li>
          ))}
        </ul>
      )}
      </div>
    </section>
  )
}

function AddProvider({ onSaved }: { onSaved: () => void }) {
  const [preset, setPreset] = useState(PROVIDER_PRESETS[0]!.id)
  const [name, setName] = useState('')
  const [baseUrl, setBaseUrl] = useState('')
  const [protocol, setProtocol] = useState<ProviderProtocol>('openai')
  const [apiKey, setApiKey] = useState('')
  const [headers, setHeaders] = useState('')
  const [models, setModels] = useState('')
  const [error, setError] = useState<string | null>(null)

  const chosen = PROVIDER_PRESETS.find((p) => p.id === preset)
  const address = chosen?.baseUrl ?? baseUrl
  // A hosted provider without its key would only fail on the first message.
  const ready = Boolean(address) && !(chosen?.needsKey && !apiKey.trim())

  const save = async () => {
    setError(null)
    try {
      await api().invoke('ai:save-provider', {
        id: null,
        name: chosen?.name ?? name,
        protocol: chosen?.protocol ?? protocol,
        baseUrl: address,
        models: models.split(/[\s,]+/).filter(Boolean),
        apiKey,
        headers
      })
      setApiKey('')
      setHeaders('')
      setName('')
      setBaseUrl('')
      setModels('')
      onSaved()
    } catch (failure) {
      // Electron prefixes remote errors with the channel; keep only the message.
      setError(failure instanceof Error ? failure.message.replace(/^.*Error: /, '') : "Couldn't save this provider.")
    }
  }

  return (
    <section aria-label="Add a provider" className="flex flex-col gap-1.5">
      <h2 className="px-1 text-sm font-medium">Add a provider</h2>
      <div className="flex flex-col gap-3 rounded-lg p-3 shadow-1">
      {/* A form, so Enter in any field adds the provider. */}
      <form
        className="contents"
        onSubmit={(e) => {
          e.preventDefault()
          if (ready) void save()
        }}
      >
      <Field label="Provider">
        <Select aria-label="Provider" value={preset} onChange={(e) => setPreset(e.target.value)}>
          {PROVIDER_PRESETS.map((option) => (
            <option key={option.id} value={option.id}>
              {option.name}
            </option>
          ))}
          <option value={CUSTOM}>Custom endpoint</option>
        </Select>
      </Field>
      {!chosen && (
        <>
          <Field label="Name">
            <Input aria-label="Name" value={name} onChange={(e) => setName(e.target.value)} />
          </Field>
          <Field label="Base URL" hint="For example https://gateway.example.com/v1">
            <Input aria-label="Base URL" value={baseUrl} onChange={(e) => setBaseUrl(e.target.value)} />
          </Field>
          <Field label="API format">
            <Select aria-label="API format" value={protocol} onChange={(e) => setProtocol(e.target.value as ProviderProtocol)}>
              <option value="openai">OpenAI-compatible</option>
              <option value="anthropic">Anthropic-compatible</option>
            </Select>
          </Field>
          <Field label="Extra headers" hint="One per line, as Name: value. Stored encrypted.">
            <textarea
              aria-label="Extra headers"
              rows={2}
              spellCheck={false}
              value={headers}
              onChange={(e) => setHeaders(e.target.value)}
              className="rounded-md bg-field px-2.5 py-1.5 font-mono text-xs text-text outline-none focus-visible:outline-2 focus-visible:outline-focus-ring"
            />
          </Field>
          <Field label="Models" hint="Only needed if the endpoint can't list its models. Separate with spaces.">
            <Input aria-label="Models" value={models} onChange={(e) => setModels(e.target.value)} />
          </Field>
        </>
      )}
      {(!chosen || chosen.needsKey) && (
        <Field label="API key" hint="Encrypted on this device and sent only to this provider.">
          <Input aria-label="API key" type="password" autoComplete="off" value={apiKey} onChange={(e) => setApiKey(e.target.value)} />
        </Field>
      )}
      {isInsecureEndpoint(address) && (
        <p role="alert" className="flex items-center gap-1.5 text-xs text-danger">
          <TriangleAlert aria-hidden size={12} strokeWidth={1.75} />
          This address isn't encrypted, so your key and pages can be read on the network.
        </p>
      )}
      {error && (
        <p role="alert" className="text-xs text-danger">
          {error}
        </p>
      )}
      <div>
        <Button type="submit" variant="primary" disabled={!ready}>
          Add provider
        </Button>
      </div>
      </form>
      </div>
    </section>
  )
}

function ProviderRow({ provider, state, onChange }: { provider: AiState['providers'][number]; state: AiState; onChange: () => void }) {
  const [models, setModels] = useState<string[]>(provider.models)
  const [error, setError] = useState<string | null>(null)
  const [checked, setChecked] = useState(false)
  const chat = state.roles.chat
  const usage = state.usage[provider.id]
  const selected = chat?.providerId === provider.id ? chat.model : ''

  const load = useCallback(async () => {
    const result = await api().invoke('ai:models', provider.id)
    setModels(result.models)
    setError(result.error)
    setChecked(true)
  }, [provider.id])

  useEffect(() => void load(), [load])

  const options = selected && !models.includes(selected) ? [selected, ...models] : models

  return (
    <li className="flex flex-col gap-2 border-b border-border p-3 last:border-b-0">
      <div className="flex items-center gap-2">
        <div className="min-w-0 flex-1">
          <div className="truncate font-medium">{provider.name}</div>
          <div className="truncate text-xs text-text-faint">{provider.baseUrl}</div>
        </div>
        <Button variant="ghost" onClick={() => void load()}>
          Test connection
        </Button>
        <IconButton
          label={`Remove ${provider.name}`}
          onClick={() => void api().invoke('ai:remove-provider', provider.id).then(onChange)}
        >
          <X size={14} strokeWidth={1.75} />
        </IconButton>
      </div>
      {error ? (
        <p role="alert" className="text-xs text-danger">
          {error}
        </p>
      ) : (
        checked && <p className="text-xs text-text-faint">Connected, {models.length} {models.length === 1 ? 'model' : 'models'} available</p>
      )}
      <div className="flex items-center justify-between gap-4">
        <span className="text-xs text-text-muted">Model for chat</span>
        <Select
          aria-label={`Chat model for ${provider.name}`}
          className="w-52"
          value={selected}
          onChange={(e) =>
            void api().invoke('ai:set-role', 'chat', { providerId: provider.id, model: e.target.value }).then(onChange)
          }
        >
          <option value="">Not used for chat</option>
          {options.map((model) => (
            <option key={model} value={model}>
              {model}
            </option>
          ))}
        </Select>
      </div>
      <div className="flex items-center justify-between gap-4">
        <span className="text-xs text-text-muted">Model for quick tasks</span>
        <Select
          aria-label={`Quick model for ${provider.name}`}
          className="w-52"
          value={state.roles.fast?.providerId === provider.id ? state.roles.fast.model : ''}
          onChange={(e) =>
            void api().invoke('ai:set-role', 'fast', { providerId: provider.id, model: e.target.value }).then(onChange)
          }
        >
          <option value="">Same as chat</option>
          {options.map((model) => (
            <option key={model} value={model}>
              {model}
            </option>
          ))}
        </Select>
      </div>
      {usage && (
        <p className="text-xs text-text-faint">
          Used {numberFormat.format(usage.inputTokens)} input and {numberFormat.format(usage.outputTokens)} output tokens
          {usage.estimatedUsd !== null && provider.firstParty && `, about ${formatUsd(usage.estimatedUsd)} at list prices`}
        </p>
      )}
    </li>
  )
}

function HostedCard({ onChange }: { onChange: () => void }) {
  return (
    <section aria-label="scTerra AI" className="flex items-center justify-between gap-4 rounded-lg p-3 shadow-1">
      <div className="min-w-0">
        <div className="font-medium">scTerra AI</div>
        <div className="text-xs text-text-faint">
          No key needed, with daily limits. Messages and pages you share go to our server and its AI provider, and we
          don't store them.
        </div>
      </div>
      <Button variant="primary" className="shrink-0" onClick={() => void api().invoke('ai:enable-hosted').then(onChange)}>
        Use scTerra AI
      </Button>
    </section>
  )
}

/** Ready-made skills not added yet, each one click away. */
function SkillGallery({ skills, onAdd }: { skills: Skill[]; onAdd: (skill: (typeof SKILL_GALLERY)[number]) => void }) {
  const have = new Set(skills.map((skill) => skill.name.toLowerCase()))
  const left = SKILL_GALLERY.filter((skill) => !have.has(skill.name.toLowerCase()))
  if (left.length === 0) return <p className="px-1 text-xs text-text-faint">You've added every skill in the gallery.</p>
  return (
    <ul aria-label="Skill gallery" className="grid grid-cols-[repeat(auto-fill,minmax(13rem,1fr))] gap-1.5">
      {left.map((skill) => (
        <li key={skill.name}>
          <button
            type="button"
            title={skill.prompt}
            aria-label={`Add ${skill.name}: ${skill.description}`}
            onClick={() => onAdd(skill)}
            className="group flex w-full items-center gap-2 rounded-md border border-border px-2.5 py-2 text-left transition-colors hover:border-border-strong hover:bg-surface-hover"
          >
            <span className="min-w-0 flex-1">
              <span className="block truncate">{skill.name}</span>
              <span className="block truncate text-xs text-text-faint">{skill.description}</span>
            </span>
            <Plus aria-hidden size={14} strokeWidth={1.75} className="shrink-0 text-text-faint group-hover:text-text" />
          </button>
        </li>
      ))}
    </ul>
  )
}

function SkillsEditor({ skills, onChange }: { skills: Skill[]; onChange: () => void }) {
  const [adding, setAdding] = useState(false)
  // Someone with no skills yet sees the gallery straight away.
  const [browsing, setBrowsing] = useState(skills.length === 0)
  const [name, setName] = useState('')
  const [prompt, setPrompt] = useState('')
  const save = (next: Skill[]) => void api().invoke('ai:save-skills', next).then(onChange)
  const close = () => {
    setAdding(false)
    setName('')
    setPrompt('')
  }

  return (
    <section aria-label="Skills" className="flex flex-col gap-1.5">
      <div className="flex items-end justify-between gap-2 px-1">
        <div className="min-w-0">
          <h2 className="text-sm font-medium">Skills</h2>
          <p className="text-xs text-text-faint">Saved prompts. Type / in the assistant to run one.</p>
        </div>
        {!adding && (
          <div className="flex shrink-0 items-center gap-1">
            <Button variant="ghost" aria-pressed={browsing} onClick={() => setBrowsing(!browsing)}>
              <LayoutGrid aria-hidden size={14} strokeWidth={1.75} />
              Gallery
            </Button>
            <Button variant="ghost" onClick={() => setAdding(true)}>
              <Plus aria-hidden size={14} strokeWidth={1.75} />
              New skill
            </Button>
          </div>
        )}
      </div>
      {skills.length === 0 && !browsing && !adding && <p className="rounded-lg border border-dashed border-border px-3 py-3 text-xs text-text-faint">No skills yet. Add one of your own, or pick some from the gallery.</p>}
      {skills.length > 0 && (
        <ul className="flex flex-col divide-y divide-border rounded-lg shadow-1">
          {skills.map((skill) => (
            <li key={skill.id} className="group flex min-h-12 items-center gap-2 px-3 py-2 first:rounded-t-lg last:rounded-b-lg hover:bg-surface-hover">
              <div className="min-w-0 flex-1">
                <div className="truncate">{skill.name}</div>
                <div className="truncate text-xs text-text-faint">{skill.prompt}</div>
              </div>
              <IconButton label={`Delete ${skill.name}`} className="opacity-0 group-hover:opacity-100 focus-visible:opacity-100" onClick={() => save(skills.filter((s) => s.id !== skill.id))}>
                <X size={14} strokeWidth={1.75} />
              </IconButton>
            </li>
          ))}
        </ul>
      )}
      {browsing && !adding && (
        <div className="flex flex-col gap-1.5 rounded-lg p-3 shadow-1">
          <p className="text-xs font-medium text-text-faint">Add from the gallery</p>
          <SkillGallery skills={skills} onAdd={(skill) => save([...skills, { id: crypto.randomUUID(), name: skill.name, prompt: skill.prompt }])} />
        </div>
      )}
      {adding && (
        <form
          className="flex flex-col gap-2 rounded-lg p-3 shadow-1"
          onSubmit={(e) => {
            e.preventDefault()
            if (!name.trim() || !prompt.trim()) return
            save([...skills, { id: crypto.randomUUID(), name: name.trim(), prompt: prompt.trim() }])
            close()
          }}
        >
          <Input aria-label="Skill name" placeholder="Name, such as Key points" autoFocus value={name} onChange={(e) => setName(e.target.value)} />
          <Input aria-label="Skill prompt" placeholder="What it asks, such as List the key points of this page" value={prompt} onChange={(e) => setPrompt(e.target.value)} />
          <div className="flex justify-end gap-1.5">
            <Button variant="ghost" onClick={close}>
              Cancel
            </Button>
            <Button type="submit" variant="primary" disabled={!name.trim() || !prompt.trim()}>
              Add skill
            </Button>
          </div>
        </form>
      )}
    </section>
  )
}

export function AiPage() {
  const [state, setState] = useState<AiState | null>(null)
  const load = useCallback(() => void api().invoke('ai:state').then(setState), [])
  useEffect(load, [load])

  if (!state) return null
  return (
    <>
      <p className="text-text-muted">
        Use your own key, a model running on this computer, or scTerra AI where it's offered. Page text is only sent
        when you ask the assistant something with the page attached.
      </p>
      {!state.keysProtected && (
        <Notice tone="problem" icon={<TriangleAlert size={13} strokeWidth={1.75} />}>
          No system keyring was found, so saved keys are only lightly protected on this device.
        </Notice>
      )}
      {state.hostedAvailable && !state.providers.some((p) => p.id === HOSTED_PROVIDER_ID) && <HostedCard onChange={load} />}
      {state.providers.length > 0 && (
        <ul aria-label="Providers" className="flex flex-col rounded-lg shadow-1">
          {state.providers.map((provider) => (
            <ProviderRow key={provider.id} provider={provider} state={state} onChange={load} />
          ))}
        </ul>
      )}
      {state.providers.length === 0 ? (
        <AddProvider onSaved={load} />
      ) : (
        <details>
          <summary className="flex h-8 cursor-default list-none items-center gap-1.5 text-text-muted hover:text-text [&::-webkit-details-marker]:hidden">
            <Plus aria-hidden size={14} strokeWidth={1.75} />
            Add another provider
          </summary>
          <div className="pt-2">
            <AddProvider onSaved={load} />
          </div>
        </details>
      )}
      <SkillsEditor skills={state.skills} onChange={load} />
      <MemoryEditor />
      {state.disabledHosts.length > 0 && (
        <section aria-label="Sites with AI off" className="flex flex-col gap-1">
          <h2 className="text-xs font-medium text-text-muted">AI is off for these sites</h2>
          <ul>
            {state.disabledHosts.map((host) => (
              <li key={host} className="flex h-9 items-center justify-between rounded-md px-2 hover:bg-surface-hover">
                {host}
                <Button variant="ghost" onClick={() => void api().invoke('ai:set-site', host, false).then(load)}>
                  Allow
                </Button>
              </li>
            ))}
          </ul>
        </section>
      )}
    </>
  )
}
