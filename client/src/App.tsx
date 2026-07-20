import {
  For,
  Show,
  createEffect,
  createSignal,
  onCleanup,
  onMount,
} from "solid-js";
import { listen } from "@tauri-apps/api/event";
import Bell from "lucide-solid/icons/bell";
import ChevronDown from "lucide-solid/icons/chevron-down";
import ChevronRight from "lucide-solid/icons/chevron-right";
import Gift from "lucide-solid/icons/gift";
import Inbox from "lucide-solid/icons/inbox";
import Paperclip from "lucide-solid/icons/paperclip";
import Pin from "lucide-solid/icons/pin";
import Plus from "lucide-solid/icons/plus";
import Search from "lucide-solid/icons/search";
import Send from "lucide-solid/icons/send";
import Settings from "lucide-solid/icons/settings";
import Smile from "lucide-solid/icons/smile";

import {
  CHAT_MESSAGE_CREATED_EVENT,
  backend,
  type BotCandidateDto,
  type MessageDto,
  type TopicDto,
} from "./backend/client";
import { type Bot, type Topic, bots, topics } from "./mockData";
import {
  closeWindow,
  minimiseWindow,
  toggleMaximiseWindow,
} from "./platform/window";

const MESSAGE_PAGE_SIZE = 12;
const HISTORY_LOAD_THRESHOLD = 80;
const BOT_STATUS_REFRESH_INTERVAL_MS = 5_000;
const DEFAULT_BOT_ENDPOINT = "127.0.0.1:7099";

function errorMessage(error: unknown) {
  if (error instanceof Error) {
    return error.message;
  }

  return String(error);
}

function findTopicById(items: Topic[], id: string): Topic | undefined {
  for (const item of items) {
    if (item.id === id) {
      return item;
    }

    const child = item.children
      ? findTopicById(item.children, id)
      : undefined;

    if (child) {
      return child;
    }
  }

  return undefined;
}

function botInitials(name: string) {
  const initials = name
    .split(/[\s._-]+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((part) => part[0]?.toUpperCase())
    .join("");

  return initials || "BT";
}

function uniqueMessages(messages: MessageDto[]) {
  const seen = new Set<string>();

  return messages.filter((message) => {
    if (seen.has(message.id)) {
      return false;
    }

    seen.add(message.id);
    return true;
  });
}

function Titlebar() {
  return (
    <div class="titlebar" data-tauri-drag-region>
      <div class="titlebar-brand" data-tauri-drag-region>
        <div class="wordmark">BotChat</div>
      </div>
      <div class="titlebar-status" data-tauri-drag-region />
      <div class="window-actions">
        <button
          aria-label="Minimise"
          class="window-action minimise"
          onClick={minimiseWindow}
        >
          <span aria-hidden="true" />
        </button>
        <button
          aria-label="Maximise"
          class="window-action maximise"
          onClick={toggleMaximiseWindow}
        >
          <span aria-hidden="true" />
        </button>
        <button
          aria-label="Close"
          class="window-action close"
          onClick={closeWindow}
        >
          <span aria-hidden="true" />
        </button>
      </div>
    </div>
  );
}

type SettingsActionProps = {
  onOpenSettings: () => void;
};

type BotRailProps = SettingsActionProps & {
  bots: () => Bot[];
  selectedBotId: () => string;
  onSelectBot: (botId: string) => void;
  onAddBot: () => void;
};

function collectExpandedTopicIds(items: Topic[]) {
  const ids = new Set<string>();

  for (const item of items) {
    if (item.children?.length) {
      ids.add(item.id);

      for (const childId of collectExpandedTopicIds(item.children)) {
        ids.add(childId);
      }
    }
  }

  return ids;
}

function BotRail(props: BotRailProps) {
  return (
    <aside class="bot-rail" aria-label="Bots">
      <For each={props.bots()}>
        {(bot) => (
          <button
            classList={{
              "bot-entry": true,
              "bot-avatar-entry": true,
              selected: props.selectedBotId() === bot.id,
              unread: bot.unread,
              online: Boolean(bot.online),
            }}
            aria-label={bot.name}
            onClick={() => props.onSelectBot(bot.id)}
          >
            {bot.initials}
            <Show when={bot.mentions}>
              <span class="mention-count">{bot.mentions}</span>
            </Show>
          </button>
        )}
      </For>
      <Show when={props.bots().length > 0}>
        <div class="rail-divider" />
      </Show>
      <button
        class="bot-entry add-entry"
        aria-label="Add bot"
        onClick={props.onAddBot}
      >
        <Plus size={18} />
      </button>
      <button
        class="bot-entry settings-entry"
        aria-label="Settings"
        onClick={() => {
          void backend.settings.open();
          props.onOpenSettings();
        }}
      >
        <Settings size={18} />
      </button>
    </aside>
  );
}

type TopicTreeProps = {
  items: Topic[];
  level?: number;
  expandedIds: () => Set<string>;
  selectedTopicId: () => string;
  onSelect: (id: string) => void;
  onToggle: (id: string) => void;
};

function TopicTree(props: TopicTreeProps) {
  const level = () => props.level ?? 0;

  return (
    <For each={props.items}>
      {(topic) => {
        const hasChildren = () => Boolean(topic.children?.length);
        const expanded = () => props.expandedIds().has(topic.id);

        return (
          <div class="topic-tree-item">
            <div
              classList={{
                "topic-row": true,
                selected: props.selectedTopicId() === topic.id,
                active: topic.unread,
                branch: hasChildren(),
              }}
              style={{ "padding-left": `${8 + level() * 14}px` }}
            >
              <Show
                when={hasChildren()}
                fallback={<span class="topic-toggle-placeholder" />}
              >
                <button
                  type="button"
                  class="topic-toggle"
                  aria-label={`${expanded() ? "Collapse" : "Expand"} ${
                    topic.name
                  }`}
                  aria-expanded={expanded()}
                  onClick={() => props.onToggle(topic.id)}
                >
                  <Show when={expanded()} fallback={<ChevronRight size={14} />}>
                    <ChevronDown size={14} />
                  </Show>
                </button>
              </Show>
              <button
                type="button"
                class="topic-select"
                onClick={() => props.onSelect(topic.id)}
              >
                <span class="symbol">#</span>
                <span class="overflow">{topic.name}</span>
                <Show when={topic.unread}>
                  <span class="unread-dot" />
                </Show>
              </button>
            </div>
            <Show when={hasChildren() && expanded()}>
              <TopicTree
                items={topic.children ?? []}
                level={level() + 1}
                expandedIds={props.expandedIds}
                selectedTopicId={props.selectedTopicId}
                onSelect={props.onSelect}
                onToggle={props.onToggle}
              />
            </Show>
          </div>
        );
      }}
    </For>
  );
}

type TopicSidebarProps = {
  topics: () => Topic[];
  selectedBotId: () => string;
  selectedBotName: () => string;
  selectedTopicId: () => string;
  onSelectTopic: (topicId: string) => void;
  onCreateTopic: () => void;
};

function TopicSidebar(props: TopicSidebarProps) {
  const [expandedIds, setExpandedIds] = createSignal(
    collectExpandedTopicIds(props.topics()),
  );
  const toggleTopic = (id: string) => {
    const collapsed = expandedIds().has(id);

    setExpandedIds((current) => {
      const next = new Set(current);

      if (next.has(id)) {
        next.delete(id);
      } else {
        next.add(id);
      }

      return next;
    });

    void backend.topic.toggleCollapsed(id, collapsed);
  };

  return (
    <aside class="topic-sidebar" aria-label="Topics">
      <header class="sidebar-header">
        <strong>{props.selectedBotName()}</strong>
        <button
          aria-label="Bot settings"
          disabled={!props.selectedBotId()}
          onClick={() => {
            const botId = props.selectedBotId();

            if (botId) {
              void backend.bot.openSettings(botId);
            }
          }}
        >
          <ChevronDown size={16} />
        </button>
      </header>
      <div class="topic-scroll">
        <div class="category-label">
          <span>Topics</span>
          <button aria-label="Create topic" onClick={props.onCreateTopic}>
            <Plus size={16} />
          </button>
        </div>
        <TopicTree
          items={props.topics()}
          expandedIds={expandedIds}
          selectedTopicId={props.selectedTopicId}
          onSelect={props.onSelectTopic}
          onToggle={toggleTopic}
        />
      </div>
    </aside>
  );
}

function TopicHeader(props: { topicName: string; hasTopic: boolean }) {
  return (
    <header class="topic-header">
      <Show when={props.hasTopic}>
        <span class="header-icon">#</span>
      </Show>
      <strong>{props.topicName}</strong>
      <div class="header-spacer" />
      <button
        aria-label="Notifications"
        onClick={() => void backend.header.toggleNotifications()}
      >
        <Bell size={18} />
      </button>
      <button
        aria-label="Pinned messages"
        onClick={() => void backend.header.openPinnedMessages()}
      >
        <Pin size={18} />
      </button>
      <button aria-label="Inbox" onClick={() => void backend.header.openInbox()}>
        <Inbox size={18} />
      </button>
      <label class="search-box">
        <input
          placeholder="Search"
          onInput={(event) =>
            void backend.header.searchMessages(event.currentTarget.value)
          }
        />
        <Search size={14} />
      </label>
    </header>
  );
}

function Messages(props: {
  topicId: string;
  loading: boolean;
  loadingOlder: boolean;
  hasMore: boolean;
  items: MessageDto[];
  scrollToBottomToken: number;
  onLoadOlder: () => Promise<void>;
}) {
  let messageList!: HTMLDivElement;
  let olderRequestActive = false;
  let lastAutoScrolledTopicId = "";
  let lastItemCount = 0;
  let sticksToBottom = true;
  const updateBottomStickiness = () => {
    sticksToBottom =
      messageList.scrollHeight - messageList.scrollTop - messageList.clientHeight <=
      HISTORY_LOAD_THRESHOLD;
  };
  const requestOlderMessages = () => {
    if (
      olderRequestActive ||
      props.loading ||
      props.loadingOlder ||
      !props.hasMore ||
      props.items.length === 0
    ) {
      return;
    }

    olderRequestActive = true;
    const previousHeight = messageList.scrollHeight;
    const previousTop = messageList.scrollTop;

    void props.onLoadOlder().finally(() => {
      requestAnimationFrame(() => {
        const heightDelta = messageList.scrollHeight - previousHeight;

        messageList.scrollTop = previousTop + heightDelta;
        olderRequestActive = false;
      });
    });
  };
  const handleScroll = () => {
    updateBottomStickiness();

    if (messageList.scrollTop <= HISTORY_LOAD_THRESHOLD) {
      requestOlderMessages();
    }
  };
  const requestOlderMessagesIfNeeded = () => {
    requestAnimationFrame(() => {
      if (!messageList || messageList.scrollHeight > messageList.clientHeight) {
        return;
      }

      requestOlderMessages();
    });
  };

  createEffect(() => {
    const topicId = props.topicId;
    const loading = props.loading;
    const itemCount = props.items.length;

    if (!loading && itemCount > 0 && topicId !== lastAutoScrolledTopicId) {
      lastAutoScrolledTopicId = topicId;
      lastItemCount = itemCount;
      requestAnimationFrame(() => {
        messageList.scrollTop = messageList.scrollHeight;
        updateBottomStickiness();
      });
    }
  });

  createEffect(() => {
    const itemCount = props.items.length;
    const loading = props.loading;
    const loadingOlder = props.loadingOlder;
    const topicId = props.topicId;

    if (
      !loading &&
      !loadingOlder &&
      topicId === lastAutoScrolledTopicId &&
      itemCount > lastItemCount &&
      sticksToBottom
    ) {
      requestAnimationFrame(() => {
        messageList.scrollTop = messageList.scrollHeight;
        updateBottomStickiness();
      });
    }

    lastItemCount = itemCount;
  });

  createEffect(() => {
    const token = props.scrollToBottomToken;

    if (token > 0) {
      requestAnimationFrame(() => {
        messageList.scrollTop = messageList.scrollHeight;
        updateBottomStickiness();
      });
    }
  });

  createEffect(() => {
    const loading = props.loading;
    const loadingOlder = props.loadingOlder;
    const hasMore = props.hasMore;
    const itemCount = props.items.length;

    if (!loading && !loadingOlder && hasMore && itemCount > 0) {
      requestOlderMessagesIfNeeded();
    }
  });

  return (
    <div class="messages" ref={messageList} onScroll={handleScroll}>
      <div class="history-loader" role="status" aria-live="polite">
        <Show
          when={props.loading}
          fallback={
            <Show
              when={props.loadingOlder}
              fallback={
                <Show
                  when={props.hasMore}
                  fallback={
                    <Show
                      when={props.items.length > 0}
                      fallback="No messages in this topic"
                    >
                      无更多历史消息
                    </Show>
                  }
                >
                  Scroll up to load older messages
                </Show>
              }
            >
              Loading older messages...
            </Show>
          }
      >
        Loading latest messages...
      </Show>
    </div>
      <For each={props.items}>
        {(message) => (
          <article class="message">
            <div class="message-body">
              <div class="message-meta">
                <strong>{message.author}</strong>
                <Show when={message.role}>
                  <span class="role">{message.role}</span>
                </Show>
                <span>{message.time}</span>
              </div>
              <p>{message.content}</p>
              <Show when={message.reactions.length > 0}>
                <div class="reactions">
                  <For each={message.reactions}>
                    {(reaction) => <button>{reaction}</button>}
                  </For>
                </div>
              </Show>
            </div>
          </article>
        )}
      </For>
    </div>
  );
}

function Composer(props: {
  topicId: string;
  topicName: string;
  botName: string;
  control: boolean;
  disabled: boolean;
  disabledPlaceholder: string;
  onSend: (content: string) => Promise<void>;
}) {
  const [value, setValue] = createSignal("");
  const [sending, setSending] = createSignal(false);
  const [error, setError] = createSignal("");
  const sendCurrentMessage = () => {
    const content = value().trim();

    if (!content || sending() || props.disabled) {
      return;
    }

    setSending(true);
    setError("");
    void props
      .onSend(content)
      .then(() => {
        setValue("");
        void backend.message.updateDraft("");
      })
      .catch((error) => {
        setError(errorMessage(error));
      })
      .finally(() => setSending(false));
  };

  return (
    <div class="composer-wrap">
      <button
        class="composer-icon"
        aria-label="Add attachment"
        onClick={() => void backend.message.openAttachmentPicker()}
      >
        <Paperclip size={17} />
      </button>
      <textarea
        rows={1}
        disabled={props.disabled}
        value={value()}
        onInput={(event) => {
          const draft = event.currentTarget.value;

          setValue(draft);
          void backend.message.updateDraft(draft);
        }}
        onKeyDown={(event) => {
          if (event.key === "Enter" && !event.shiftKey && !event.isComposing) {
            event.preventDefault();
            sendCurrentMessage();
          }
        }}
        placeholder={
          props.disabled
            ? props.disabledPlaceholder
            : props.control
              ? `Command ${props.botName}`
              : `Message #${props.topicName}`
        }
      />
      <button
        class="composer-icon"
        aria-label="Gift"
        onClick={() => void backend.message.openGiftPicker()}
      >
        <Gift size={17} />
      </button>
      <button
        class="composer-icon"
        aria-label="GIF picker"
        onClick={() => void backend.message.openGifPicker()}
      >
        GIF
      </button>
      <button
        class="composer-icon"
        aria-label="Emoji picker"
        onClick={() => void backend.message.openEmojiPicker()}
      >
        <Smile size={17} />
      </button>
      <button
        class="send-button"
        disabled={!value().trim() || sending() || props.disabled}
        onClick={sendCurrentMessage}
      >
        <Send size={16} />
      </button>
      <Show when={error()}>
        <div class="composer-error">{error()}</div>
      </Show>
    </div>
  );
}

function SettingsView(props: {
  onClose: () => void;
  onChatConnected: () => void;
}) {
  const [activeSection, setActiveSection] = createSignal("my-account");
  const [botEndpoint, setBotEndpoint] = createSignal(DEFAULT_BOT_ENDPOINT);
  const [backendPublicKey, setBackendPublicKey] = createSignal("");
  const [accountId, setAccountId] = createSignal("");
  const [displayName, setDisplayName] = createSignal("Tauri User");
  const [chatStatus, setChatStatus] = createSignal("Not connected");
  const [chatConnected, setChatConnected] = createSignal(false);
  const [chatAction, setChatAction] = createSignal<"connect" | null>(null);
  const chatBusy = () => chatAction() !== null;
  const selectSection = (sectionId: string) => {
    setActiveSection(sectionId);
    void backend.settings.selectSection(sectionId);
  };
  const applyChatStatus = (status: {
    connected: boolean;
    authenticated: boolean;
    message: string;
  }) => {
    setChatConnected(status.connected && status.authenticated);
    setChatStatus(status.message);
  };
  const connectBotEndpoint = async () => {
    if (chatBusy()) {
      return;
    }

    setChatAction("connect");
    setChatStatus("Connecting...");

    try {
      const status = await backend.chat.connect(
        botEndpoint(),
        backendPublicKey(),
        accountId().trim() || null,
        displayName(),
      );

      applyChatStatus(status);

      if (status.authenticated) {
        props.onChatConnected();
      }
    } catch (error) {
      setChatConnected(false);
      setChatStatus(errorMessage(error));
    } finally {
      setChatAction(null);
    }
  };

  void backend.chat.status().then(applyChatStatus).catch((error) => {
    setChatStatus(errorMessage(error));
  });

  return (
    <div class="settings-popup-backdrop" onMouseDown={props.onClose}>
      <section
        class="settings-popup"
        role="dialog"
        aria-modal="true"
        aria-label="Settings"
        onMouseDown={(event) => event.stopPropagation()}
      >
        <button
          class="settings-close"
          aria-label="Close settings"
          onClick={props.onClose}
        >
          <span aria-hidden="true" />
        </button>
        <aside class="settings-nav">
          <div class="settings-nav-group">
            <span>User Settings</span>
            <button
              classList={{
                "settings-nav-item": true,
                selected: activeSection() === "my-account",
              }}
              onClick={() => selectSection("my-account")}
            >
              My Account
            </button>
            <button
              classList={{
                "settings-nav-item": true,
                selected: activeSection() === "profile",
              }}
              onClick={() => selectSection("profile")}
            >
              Profile
            </button>
            <button
              classList={{
                "settings-nav-item": true,
                selected: activeSection() === "privacy",
              }}
              onClick={() => selectSection("privacy")}
            >
              Privacy
            </button>
            <button
              classList={{
                "settings-nav-item": true,
                selected: activeSection() === "notifications",
              }}
              onClick={() => selectSection("notifications")}
            >
              Notifications
            </button>
          </div>
          <div class="settings-nav-group">
            <span>App Settings</span>
            <button
              classList={{
                "settings-nav-item": true,
                selected: activeSection() === "appearance",
              }}
              onClick={() => selectSection("appearance")}
            >
              Appearance
            </button>
            <button
              classList={{
                "settings-nav-item": true,
                selected: activeSection() === "text-images",
              }}
              onClick={() => selectSection("text-images")}
            >
              Text & Images
            </button>
            <button
              classList={{
                "settings-nav-item": true,
                selected: activeSection() === "keybinds",
              }}
              onClick={() => selectSection("keybinds")}
            >
              Keybinds
            </button>
          </div>
        </aside>
        <main class="settings-content">
          <header class="settings-header">
            <div>
              <h1>My Account</h1>
              <p>Local GUI settings placeholder for the Tauri client.</p>
            </div>
          </header>
          <section class="settings-section">
            <h2>Bot Connection</h2>
            <form
              class="settings-form"
              onSubmit={(event) => {
                event.preventDefault();
                void connectBotEndpoint();
              }}
            >
              <label class="settings-field">
                <span>Endpoint</span>
                <input
                  class="settings-input"
                  value={botEndpoint()}
                  onInput={(event) => setBotEndpoint(event.currentTarget.value)}
                />
              </label>
              <label class="settings-field">
                <span>Backend Public Key</span>
                <input
                  class="settings-input"
                  value={backendPublicKey()}
                  onInput={(event) =>
                    setBackendPublicKey(event.currentTarget.value)
                  }
                />
              </label>
              <label class="settings-field">
                <span>Account ID</span>
                <input
                  class="settings-input"
                  value={accountId()}
                  onInput={(event) => setAccountId(event.currentTarget.value)}
                />
              </label>
              <label class="settings-field">
                <span>Display Name</span>
                <input
                  class="settings-input"
                  value={displayName()}
                  onInput={(event) => setDisplayName(event.currentTarget.value)}
                />
              </label>
              <div class="settings-actions">
                <button
                  type="submit"
                  class="settings-button"
                  disabled={chatBusy()}
                >
                  <Show when={chatAction() === "connect"} fallback="Connect">
                    Connecting
                  </Show>
                </button>
              </div>
              <p
                classList={{
                  "settings-status": true,
                  connected: chatConnected(),
                }}
              >
                {chatStatus()}
              </p>
            </form>
          </section>
          <section class="settings-section">
            <h2>Account Preview</h2>
            <div class="settings-row">
              <span>Username</span>
              <strong>Mira</strong>
            </div>
            <div class="settings-row">
              <span>Display ID</span>
              <strong>#1508</strong>
            </div>
            <div class="settings-row">
              <span>Status</span>
              <strong>Online</strong>
            </div>
          </section>
          <section class="settings-section">
            <h2>Appearance</h2>
            <label class="settings-toggle">
              <input
                type="checkbox"
                checked
                onChange={(event) =>
                  void backend.settings.updateBoolean(
                    "compactMessageLayout",
                    event.currentTarget.checked,
                  )
                }
              />
              <span>Compact message layout</span>
            </label>
            <label class="settings-toggle">
              <input
                type="checkbox"
                onChange={(event) =>
                  void backend.settings.updateBoolean(
                    "markdownPreview",
                    event.currentTarget.checked,
                  )
                }
              />
              <span>Show markdown preview</span>
            </label>
          </section>
        </main>
      </section>
    </div>
  );
}

function AddBotPopup(props: {
  existingBots: () => Bot[];
  onClose: () => void;
  onBotAdded: (bot: Bot) => void;
}) {
  const [query, setQuery] = createSignal("");
  const [candidates, setCandidates] = createSignal<BotCandidateDto[]>([]);
  const [loading, setLoading] = createSignal(true);
  const [addingAccountId, setAddingAccountId] = createSignal("");
  const [error, setError] = createSignal("");

  const existingBotIds = () => {
    const ids = new Set<string>();

    for (const bot of props.existingBots()) {
      ids.add(bot.id);

      if (bot.accountId) {
        ids.add(bot.accountId);
      }
    }

    return ids;
  };
  const filteredCandidates = () => {
    const needle = query().trim().toLowerCase();
    const used = existingBotIds();

    return candidates().filter((candidate) => {
      if (used.has(candidate.account_id)) {
        return false;
      }

      if (!needle) {
        return true;
      }

      return (
        candidate.display_name.toLowerCase().includes(needle) ||
        candidate.account_id.toLowerCase().includes(needle)
      );
    });
  };
  const addCandidate = async (candidate: BotCandidateDto) => {
    if (addingAccountId()) {
      return;
    }

    setAddingAccountId(candidate.account_id);
    setError("");

    try {
      const created = await backend.bot.add(
        candidate.account_id,
        candidate.display_name,
      );

      props.onBotAdded({
        id: created.id,
        accountId: created.account_id ?? candidate.account_id,
        name: created.name,
        initials: created.initials || botInitials(created.name),
        online: candidate.online || created.online,
      });
      props.onClose();
    } catch (error) {
      setError(errorMessage(error));
    } finally {
      setAddingAccountId("");
    }
  };

  onMount(() => {
    void backend.bot
      .listCandidates()
      .then(setCandidates)
      .catch((error) => setError(errorMessage(error)))
      .finally(() => setLoading(false));
  });

  return (
    <div class="bot-popup-backdrop" onMouseDown={props.onClose}>
      <section
        class="bot-popup"
        role="dialog"
        aria-modal="true"
        aria-label="Add bot"
        onMouseDown={(event) => event.stopPropagation()}
      >
        <button
          class="settings-close bot-popup-close"
          aria-label="Close add bot"
          onClick={props.onClose}
        >
          <span aria-hidden="true" />
        </button>
        <div class="bot-form">
          <header class="bot-form-header">
            <h2>Add Bot</h2>
          </header>
          <label class="settings-field">
            <span>Search Users</span>
            <input
              class="settings-input"
              value={query()}
              autofocus
              placeholder="Name or account ID"
              onInput={(event) => setQuery(event.currentTarget.value)}
            />
          </label>
          <div class="bot-candidate-list">
            <Show
              when={!loading()}
              fallback={<div class="bot-empty-state">Loading users...</div>}
            >
              <Show
                when={filteredCandidates().length > 0}
                fallback={
                  <div class="bot-empty-state">
                    {candidates().length === 0
                      ? "No users available"
                      : "No matching users"}
                  </div>
                }
              >
                <For each={filteredCandidates()}>
                  {(candidate) => (
                    <div class="bot-candidate-row">
                      <div
                        classList={{
                          "bot-candidate-avatar": true,
                          online: candidate.online,
                        }}
                      >
                        {candidate.initials || botInitials(candidate.display_name)}
                      </div>
                      <div class="bot-candidate-main">
                        <strong>{candidate.display_name}</strong>
                        <span>{candidate.account_id}</span>
                      </div>
                      <button
                        type="button"
                        class="settings-button"
                        disabled={Boolean(addingAccountId())}
                        onClick={() => void addCandidate(candidate)}
                      >
                        <Show
                          when={addingAccountId() === candidate.account_id}
                          fallback="Add"
                        >
                          Adding
                        </Show>
                      </button>
                    </div>
                  )}
                </For>
              </Show>
            </Show>
          </div>
          <div class="settings-actions">
            <button
              type="button"
              class="settings-button secondary"
              onClick={props.onClose}
            >
              Cancel
            </button>
          </div>
          <Show when={error()}>
            <p class="settings-status">{error()}</p>
          </Show>
        </div>
      </section>
    </div>
  );
}

export default function App() {
  const [settingsOpen, setSettingsOpen] = createSignal(false);
  const [addBotOpen, setAddBotOpen] = createSignal(false);
  const [chatConnected, setChatConnected] = createSignal(false);
  const [botList, setBotList] = createSignal<Bot[]>(bots);
  const [selectedBotId, setSelectedBotId] = createSignal(bots[0]?.id ?? "");
  const [topicList, setTopicList] = createSignal<Topic[]>(topics);
  const [selectedTopicId, setSelectedTopicId] = createSignal(
    topics[0]?.id ?? "",
  );
  const [topicMessages, setTopicMessages] = createSignal<MessageDto[]>([]);
  const [messagesLoading, setMessagesLoading] = createSignal(false);
  const [olderMessagesLoading, setOlderMessagesLoading] = createSignal(false);
  const [hasMoreMessages, setHasMoreMessages] = createSignal(false);
  const [scrollToBottomToken, setScrollToBottomToken] = createSignal(0);
  let messageLoadToken = 0;
  const selectedBot = () =>
    botList().find((bot) => bot.id === selectedBotId());
  const selectedBotName = () => selectedBot()?.name ?? "No bot";
  const selectedBotAddress = () =>
    selectedBot()?.accountId ?? selectedBot()?.id ?? selectedBotId();
  const selectedTopic = () =>
    findTopicById(topicList(), selectedTopicId());
  const selectedTopicName = () =>
    selectedTopic()?.name ?? "No topic";
  const hasSelectedTopic = () => Boolean(selectedTopicId());
  const isControlTopic = (topicId: string) =>
    findTopicById(topicList(), topicId)?.kind === "control";
  const canUseSelectedTopic = () =>
    Boolean(chatConnected() && selectedTopicId() && selectedBotAddress());
  const composerDisabledPlaceholder = () => {
    if (!chatConnected()) {
      return "Connect to chat server";
    }

    if (!selectedBotAddress()) {
      return "No bot selected";
    }

    return "No topic selected";
  };
  const backendTopicId = (topicId: string) =>
    isControlTopic(topicId) ? "control" : topicId;
  const loadMessagesForTopic = (topicId: string) => {
    const token = ++messageLoadToken;
    const wireTopicId = backendTopicId(topicId);
    const botAccountId = selectedBotAddress();

    if (!topicId || !botAccountId) {
      setMessagesLoading(false);
      setOlderMessagesLoading(false);
      setHasMoreMessages(false);
      setTopicMessages([]);
      return;
    }

    setMessagesLoading(true);
    setOlderMessagesLoading(false);
    setHasMoreMessages(false);
    setTopicMessages([]);
    void backend.message
      .listForTopic(wireTopicId, {
        targetBotAccountId: botAccountId,
        limit: MESSAGE_PAGE_SIZE,
        beforeMessageId: null,
      })
      .then((page) => {
        if (token !== messageLoadToken) {
          return;
        }

        setTopicMessages(uniqueMessages(page.messages));
        setHasMoreMessages(page.has_more);
      })
      .finally(() => {
        if (token === messageLoadToken) {
          setMessagesLoading(false);
        }
      });
  };
  const loadOlderMessages = async () => {
    if (
      messagesLoading() ||
      olderMessagesLoading() ||
      !hasMoreMessages() ||
      topicMessages().length === 0
    ) {
      return;
    }

    const topicId = selectedTopicId();
    const wireTopicId = backendTopicId(topicId);
    const botAccountId = selectedBotAddress();
    const beforeMessageId = topicMessages()[0]?.id;

    if (!beforeMessageId || !botAccountId) {
      return;
    }

    setOlderMessagesLoading(true);

    try {
      const page = await backend.message.listForTopic(wireTopicId, {
        targetBotAccountId: botAccountId,
        limit: MESSAGE_PAGE_SIZE,
        beforeMessageId,
      });

      if (topicId !== selectedTopicId()) {
        return;
      }

      setTopicMessages((current) => {
        const currentIds = new Set(current.map((message) => message.id));
        const olderMessages = page.messages.filter(
          (message) => !currentIds.has(message.id),
        );

        return [...olderMessages, ...current];
      });
      setHasMoreMessages(page.has_more);
    } finally {
      if (topicId === selectedTopicId()) {
        setOlderMessagesLoading(false);
      }
    }
  };
  const sendMessage = async (content: string) => {
    const topicId = selectedTopicId();
    const wireTopicId = backendTopicId(topicId);
    const botAccountId = selectedBotAddress();

    if (!chatConnected()) {
      throw new Error("chat server is not connected");
    }

    if (!topicId) {
      throw new Error("no topic selected");
    }

    if (!botAccountId) {
      throw new Error("no bot selected");
    }

    const message = await backend.message.send(wireTopicId, content, botAccountId);

    if (messageMatchesCurrentView(message)) {
      setTopicMessages((current) => {
        if (current.some((item) => item.id === message.id)) {
          return current;
        }

        return [...current, message];
      });
      setScrollToBottomToken((token) => token + 1);
    }
  };
  const selectBot = (botId: string) => {
    setSelectedBotId(botId);
    void backend.bot.select(botId);
    void loadTopicsForBot(botAddressForId(botId));
  };
  const addBot = (bot: Bot) => {
    setBotList((current) => {
      if (current.some((item) => item.id === bot.id)) {
        return current;
      }

      return [...current, bot];
    });
    setSelectedBotId(bot.id);
    void backend.bot.select(bot.id);
    void loadTopicsForBot(bot.accountId ?? bot.id);
  };
  const botAddressForId = (botId: string) => {
    const bot = botList().find((item) => item.id === botId);

    return bot?.accountId ?? bot?.id ?? botId;
  };
  const applySavedBots = (
    savedBots: Awaited<ReturnType<typeof backend.bot.listSaved>>,
  ) => {
    const nextBots = savedBots.map((bot) => ({
      id: bot.id,
      accountId: bot.account_id ?? undefined,
      name: bot.name,
      initials: bot.initials || botInitials(bot.name),
      online: bot.online,
    }));

    setBotList(nextBots);

    if (!nextBots.some((bot) => bot.id === selectedBotId())) {
      const nextSelectedBotId = nextBots[0]?.id ?? "";

      setSelectedBotId(nextSelectedBotId);

      if (nextSelectedBotId) {
        void backend.bot.select(nextSelectedBotId);
      }
    }
  };
  const loadSavedBots = async () => {
    if (!chatConnected()) {
      setBotList([]);
      setSelectedBotId("");
      return;
    }

    applySavedBots(await backend.bot.listSaved());
  };
  const applyTopics = (nextTopics: TopicDto[]) => {
    const mappedTopics = nextTopics.map((topic) => ({
      id: topic.id,
      name: topic.name,
      kind: topic.kind,
    }));

    setTopicList(mappedTopics);

    if (!mappedTopics.some((topic) => topic.id === selectedTopicId())) {
      const nextSelectedTopicId = mappedTopics[0]?.id ?? "";

      setSelectedTopicId(nextSelectedTopicId);

      if (nextSelectedTopicId) {
        void backend.topic.select(nextSelectedTopicId);
      }
    }
  };
  const loadTopicsForBot = async (botAccountId: string) => {
    if (!chatConnected()) {
      setTopicList([]);
      setSelectedTopicId("");
      return;
    }

    if (!botAccountId) {
      setTopicList([]);
      setSelectedTopicId("");
      return;
    }

    try {
      applyTopics(await backend.topic.list(botAccountId));
    } catch (error) {
      setTopicList([]);
      setSelectedTopicId("");

      if (import.meta.env.DEV) {
        console.warn("topic list failed", error);
      }
    }
  };
  const loadTopics = async () => {
    await loadTopicsForBot(selectedBotAddress());
  };
  const appendIncomingMessage = (message: MessageDto) => {
    if (!messageMatchesCurrentView(message)) {
      return;
    }

    setTopicMessages((current) => {
      if (current.some((item) => item.id === message.id)) {
        return current;
      }

      return [...current, message];
    });
  };
  const messageMatchesCurrentView = (message: MessageDto) => {
    const botAccountId = selectedBotAddress();

    if (!botAccountId) {
      return false;
    }

    return (
      message.topic_id === backendTopicId(selectedTopicId()) &&
      (message.sender_account_id === botAccountId ||
        message.target_bot_account_id === botAccountId)
    );
  };
  const subscribeCurrentBot = () => {
    const botAccountId = selectedBotAddress();

    if (!chatConnected() || !botAccountId) {
      return;
    }

    void backend.message.subscribeBot(botAccountId).catch((error) => {
      if (import.meta.env.DEV) {
        console.warn("message subscription failed", error);
      }
    });
  };
  const handleChatConnected = () => {
    setChatConnected(true);
    void loadSavedBots().then(loadTopics).finally(() => {
      refreshCurrentTopic();
      subscribeCurrentBot();
    });
  };
  const selectTopic = (topicId: string) => {
    setSelectedTopicId(topicId);
    void backend.topic.select(topicId);
  };
  const createTopic = () => {
    void backend.topic.create(null).then((created) => {
      const topic: Topic = {
        id: created.id,
        name: created.name,
        kind: created.kind,
      };

      setTopicList((current) => [...current, topic]);
      selectTopic(topic.id);
    });
  };
  const openSettings = () => setSettingsOpen(true);
  const closeSettings = () => {
    void backend.settings.close();
    setSettingsOpen(false);
  };
  const refreshCurrentTopic = () => loadMessagesForTopic(selectedTopicId());

  onMount(() => {
    let unlistenMessages: (() => void) | undefined;
    let cleanedUp = false;

    void listen<MessageDto>(CHAT_MESSAGE_CREATED_EVENT, (event) => {
      appendIncomingMessage(event.payload);
    })
      .then((unlisten) => {
        if (cleanedUp) {
          unlisten();
        } else {
          unlistenMessages = unlisten;
        }
      })
      .catch((error) => {
        if (import.meta.env.DEV) {
          console.warn("message event listener failed", error);
        }
      });

    void backend.chat
      .autoConnect()
      .then((status) => {
        if (status.authenticated) {
          handleChatConnected();
        } else {
          setChatConnected(false);
          setBotList([]);
          setSelectedBotId("");
          setTopicList([]);
          setSelectedTopicId("");
        }
      })
      .catch((error) => {
        setChatConnected(false);
        setBotList([]);
        setSelectedBotId("");
        setTopicList([]);
        setSelectedTopicId("");

        if (import.meta.env.DEV) {
          console.warn("chat auto-connect failed", error);
        }
      });

    const botStatusRefreshTimer = window.setInterval(() => {
      if (!chatConnected()) {
        return;
      }

      void loadSavedBots().catch((error) => {
        if (import.meta.env.DEV) {
          console.warn("bot status refresh failed", error);
        }
      });
    }, BOT_STATUS_REFRESH_INTERVAL_MS);

    onCleanup(() => {
      cleanedUp = true;
      unlistenMessages?.();
      window.clearInterval(botStatusRefreshTimer);
    });
  });

  createEffect(() => {
    const topicId = selectedTopicId();

    selectedBotId();
    chatConnected();
    loadMessagesForTopic(topicId);
    subscribeCurrentBot();
  });

  return (
    <div class="app">
      <Titlebar />
      <div class="layout">
        <BotRail
          bots={botList}
          selectedBotId={selectedBotId}
          onSelectBot={selectBot}
          onAddBot={() => setAddBotOpen(true)}
          onOpenSettings={openSettings}
        />
        <TopicSidebar
          topics={topicList}
          selectedBotId={selectedBotId}
          selectedBotName={selectedBotName}
          selectedTopicId={selectedTopicId}
          onSelectTopic={selectTopic}
          onCreateTopic={createTopic}
        />
        <main class="content">
          <TopicHeader
            topicName={selectedTopicName()}
            hasTopic={hasSelectedTopic()}
          />
          <section class="chat-surface">
            <Messages
              topicId={selectedTopicId()}
              loading={messagesLoading()}
              loadingOlder={olderMessagesLoading()}
              hasMore={hasMoreMessages()}
              items={topicMessages()}
              scrollToBottomToken={scrollToBottomToken()}
              onLoadOlder={loadOlderMessages}
            />
            <Composer
              topicId={selectedTopicId()}
              topicName={selectedTopicName()}
              botName={selectedBotName()}
              control={isControlTopic(selectedTopicId())}
              disabled={!canUseSelectedTopic()}
              disabledPlaceholder={composerDisabledPlaceholder()}
              onSend={sendMessage}
            />
          </section>
        </main>
        <Show when={settingsOpen()}>
          <SettingsView
            onClose={closeSettings}
            onChatConnected={handleChatConnected}
          />
        </Show>
        <Show when={addBotOpen()}>
          <AddBotPopup
            existingBots={botList}
            onClose={() => setAddBotOpen(false)}
            onBotAdded={addBot}
          />
        </Show>
      </div>
    </div>
  );
}
