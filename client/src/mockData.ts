export type Bot = {
  id: string;
  accountId?: string;
  name: string;
  initials: string;
  online?: boolean;
  unread?: boolean;
  mentions?: number;
  selected?: boolean;
};

export type Topic = {
  id: string;
  name: string;
  kind: "text" | "control";
  unread?: boolean;
  selected?: boolean;
  children?: Topic[];
};

export type Message = {
  id: string;
  author: string;
  role?: string;
  time: string;
  content: string;
  reactions?: string[];
  tail?: boolean;
};

export const bots: Bot[] = [];

export const topics: Topic[] = [];

export const messages: Message[] = [];
