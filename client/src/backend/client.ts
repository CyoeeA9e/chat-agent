import { invoke } from "@tauri-apps/api/core";

export const CHAT_MESSAGE_CREATED_EVENT = "chat-message-created";

export type UiAck = {
  ok: boolean;
  domain: string;
  action: string;
  message: string;
};

export type TopicToggleStub = {
  id: string;
  collapsed: boolean;
};

export type CreatedTopicStub = {
  id: string;
  parent_topic_id: string | null;
  name: string;
  kind: "text";
};

export type TopicDto = {
  id: string;
  name: string;
  kind: "text" | "control";
};

export type CreatedBotStub = {
  id: string;
  account_id: string | null;
  name: string;
  initials: string;
  online: boolean;
};

export type BotCandidateDto = {
  account_id: string;
  display_name: string;
  initials: string;
  online: boolean;
};

export type PickerStub = {
  picker: "attachment" | "gift" | "gif" | "emoji";
  opened: boolean;
};

export type SettingBoolStub = {
  key: string;
  value: boolean;
};

export type MessageDto = {
  id: string;
  topic_id: string;
  sender_account_id: string;
  target_bot_account_id: string | null;
  author: string;
  role: string | null;
  time: string;
  content: string;
  reactions: string[];
  pending: boolean;
};

export type MessagePageDto = {
  topic_id: string;
  messages: MessageDto[];
  has_more: boolean;
};

export type ChatStatusDto = {
  connected: boolean;
  authenticated: boolean;
  account_id: string | null;
  server_addr: string | null;
  message: string;
};

function ack(domain: string, action: string, message = "handled locally"): UiAck {
  return {
    ok: true,
    domain,
    action,
    message,
  };
}

function isTauriRuntime() {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function localBotInitials(name: string) {
  const initials = name
    .split(/[\s._-]+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((part) => part[0]?.toUpperCase())
    .join("");

  return initials || "BT";
}

function localMessagesForTopic(topicId: string): MessageDto[] {
  void topicId;

  return [];
}

function localMessagePage(
  topicId: string,
  limit: number,
  beforeMessageId: string | null,
): MessagePageDto {
  const allMessages = localMessagesForTopic(topicId);
  const endIndex = beforeMessageId
    ? allMessages.findIndex((message) => message.id === beforeMessageId)
    : allMessages.length;
  const resolvedEndIndex = endIndex >= 0 ? endIndex : allMessages.length;
  const startIndex = Math.max(0, resolvedEndIndex - limit);

  return {
    topic_id: topicId,
    messages: allMessages.slice(startIndex, resolvedEndIndex),
    has_more: startIndex > 0,
  };
}

async function invokeBackend<T>(
  command: string,
  args: Record<string, unknown> | undefined,
  fallback: T,
): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    if (import.meta.env.DEV) {
      console.warn(`backend command failed: ${command}`, error);
    }

    if (isTauriRuntime()) {
      throw error;
    }

    return fallback;
  }
}

export const backend = {
  lifecycle: {
    frontendReady: () =>
      invokeBackend("frontend_ready", undefined, ack("lifecycle", "frontend_ready")),
  },
  chat: {
    status: () =>
      invokeBackend<ChatStatusDto>("chat_status", undefined, {
        connected: false,
        authenticated: false,
        account_id: null,
        server_addr: null,
        message: "not connected",
      }),
    autoConnect: () =>
      invokeBackend<ChatStatusDto>("chat_auto_connect", undefined, {
        connected: false,
        authenticated: false,
        account_id: null,
        server_addr: null,
        message: "no saved connection",
      }),
    connect: (
      serverAddr: string,
      serverPublicKey: string,
      accountId: string | null,
      displayName: string,
    ) =>
      invokeBackend<ChatStatusDto>(
        "chat_connect",
        { serverAddr, serverPublicKey, accountId, displayName },
        {
          connected: false,
          authenticated: false,
          account_id: null,
          server_addr: null,
          message: "Tauri runtime is not available",
        },
      ),
  },
  bot: {
    select: (botId: string) =>
      invokeBackend(
        "select_bot",
        { botId },
        ack("bot", "select_bot"),
      ),
    listCandidates: () =>
      invokeBackend<BotCandidateDto[]>("list_bot_candidates", undefined, []),
    listSaved: () =>
      invokeBackend<CreatedBotStub[]>("list_saved_bots", undefined, []),
    add: (botAccountId: string | null, botName: string) => {
      const name = botName.trim() || "New Bot";

      return invokeBackend<CreatedBotStub>("add_bot", { botAccountId, botName }, {
        id: botAccountId || `local-bot-${Date.now()}`,
        account_id: botAccountId,
        name,
        initials: localBotInitials(name),
        online: false,
      });
    },
    openSettings: (botId: string) =>
      invokeBackend(
        "open_bot_settings",
        { botId },
        ack("bot", "open_bot_settings"),
      ),
  },
  topic: {
    list: (botAccountId: string) =>
      invokeBackend<TopicDto[]>("list_topics", { botAccountId }, []),
    select: (topicId: string) =>
      invokeBackend(
        "select_topic",
        { topicId },
        ack("topic", "select_topic"),
      ),
    toggleCollapsed: (topicId: string, collapsed: boolean) =>
      invokeBackend<TopicToggleStub>(
        "toggle_topic_collapsed",
        { topicId, collapsed },
        { id: topicId, collapsed },
      ),
    create: (parentTopicId: string | null = null) =>
      invokeBackend<CreatedTopicStub>(
        "create_topic",
        { parentTopicId },
        {
          id: "local-topic",
          parent_topic_id: parentTopicId,
          name: "new-topic",
          kind: "text",
        },
      ),
  },
  header: {
    toggleNotifications: () =>
      invokeBackend(
        "toggle_notifications",
        undefined,
        ack("header", "toggle_notifications"),
      ),
    openPinnedMessages: () =>
      invokeBackend(
        "open_pinned_messages",
        undefined,
        ack("header", "open_pinned_messages"),
      ),
    openInbox: () =>
      invokeBackend("open_inbox", undefined, ack("header", "open_inbox")),
    searchMessages: (query: string) =>
      invokeBackend(
        "search_messages",
        { query },
        ack("header", "search_messages"),
      ),
    markTopicRead: (topicId: string) =>
      invokeBackend(
        "mark_topic_read",
        { topicId },
        ack("header", "mark_topic_read"),
      ),
  },
  message: {
    subscribeBot: (botAccountId: string) =>
      invokeBackend(
        "subscribe_bot_messages",
        { botAccountId },
        ack("message", "subscribe_bot_messages"),
      ),
    listForTopic: (
      topicId: string,
      options: {
        targetBotAccountId?: string | null;
        limit?: number;
        beforeMessageId?: string | null;
      } = {},
    ) =>
      invokeBackend<MessagePageDto>(
        "list_topic_messages",
        {
          topicId,
          targetBotAccountId: options.targetBotAccountId ?? null,
          limit: options.limit ?? null,
          beforeMessageId: options.beforeMessageId ?? null,
        },
        localMessagePage(topicId, options.limit ?? 12, options.beforeMessageId ?? null),
      ),
    updateDraft: (draft: string) =>
      invokeBackend(
        "update_message_draft",
        { draft },
        ack("message", "update_message_draft"),
      ),
    send: (topicId: string, content: string, targetBotAccountId: string | null) =>
      invokeBackend<MessageDto>(
        "send_message",
        { topicId, targetBotAccountId, content },
        {
          id: "local-message",
          topic_id: topicId,
          sender_account_id: "local",
          target_bot_account_id: targetBotAccountId,
          author: "You",
          role: "local",
          time: "Just now",
          content,
          reactions: [],
          pending: false,
        },
      ),
    openAttachmentPicker: () =>
      invokeBackend<PickerStub>("open_attachment_picker", undefined, {
        picker: "attachment",
        opened: false,
      }),
    openGiftPicker: () =>
      invokeBackend<PickerStub>("open_gift_picker", undefined, {
        picker: "gift",
        opened: false,
      }),
    openGifPicker: () =>
      invokeBackend<PickerStub>("open_gif_picker", undefined, {
        picker: "gif",
        opened: false,
      }),
    openEmojiPicker: () =>
      invokeBackend<PickerStub>("open_emoji_picker", undefined, {
        picker: "emoji",
        opened: false,
      }),
  },
  settings: {
    open: () =>
      invokeBackend("open_settings", undefined, ack("settings", "open_settings")),
    close: () =>
      invokeBackend("close_settings", undefined, ack("settings", "close_settings")),
    selectSection: (sectionId: string) =>
      invokeBackend(
        "select_settings_section",
        { sectionId },
        ack("settings", "select_settings_section"),
      ),
    updateBoolean: (key: "compactMessageLayout" | "markdownPreview", value: boolean) =>
      invokeBackend<SettingBoolStub>(
        "update_setting_bool",
        { key, value },
        { key, value },
      ),
  },
};
