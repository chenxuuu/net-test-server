// WebSocket Message Types
export type PortType = 'tcp' | 'udp' | 'tls' | 'ws' | 'wss';

export interface WsPortCreated {
  action: 'port';
  port: number;
  type: PortType;
}

export interface WsClientConnected {
  action: 'connected';
  client: string;
  addr: string;
}

export interface WsPortClosed {
  action: 'port_closed';
  port: number;
}

export interface WsClientDisconnected {
  action: 'closed';
  client: string;
}

export interface WsDataReceived {
  action: 'data';
  client: string;
  data: string;
  hex: boolean;
}

export interface WsError {
  action: 'error';
  msg: string;
}

export type WsMessage =
  | WsPortCreated
  | WsPortClosed
  | WsClientConnected
  | WsClientDisconnected
  | WsDataReceived
  | WsError;

// Client state
export interface Client {
  id: string;
  addr: string;
  connectedAt: Date;
}

// Message log entry
export interface MessageEntry {
  id: string;
  type: 'system' | 'incoming' | 'outgoing' | 'error';
  clientId?: string;
  data: string;
  hex?: boolean;
  timestamp: Date;
}

// App state
export interface AppState {
  connected: boolean;
  port: number | null;
  portType: PortType | null;
  clients: Map<string, Client>;
  selectedClient: string | null;
  messages: MessageEntry[];
  stats: {
    messageCount: number;
    rxBytes: number;
    txBytes: number;
  };
}
