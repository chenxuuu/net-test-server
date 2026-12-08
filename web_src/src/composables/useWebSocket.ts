import { ref, reactive, readonly } from 'vue';
import type { Client, MessageEntry, PortType, WsMessage } from '../types';
import { generateId, textToHex } from '../utils';
import {
  HEARTBEAT_INTERVAL,
  MAX_RECONNECT_ATTEMPTS,
  RECONNECT_DELAY,
  WS_PATH,
} from '../config';

export function useWebSocket() {
  const ws = ref<WebSocket | null>(null);
  const connected = ref(false);
  const port = ref<number | null>(null);
  const portType = ref<PortType | null>(null);
  const clients = reactive<Map<string, Client>>(new Map());
  const selectedClient = ref<string | null>(null);
  const messages = ref<MessageEntry[]>([]);

  const stats = reactive({
    messageCount: 0,
    rxBytes: 0,
    txBytes: 0,
  });

  let reconnectAttempts = 0;
  let heartbeatTimer: ReturnType<typeof setInterval> | null = null;
  let reconnectTimer: ReturnType<typeof setTimeout> | null = null;
  let manuallyClosed = false;

  function clearHeartbeat() {
    if (heartbeatTimer !== null) {
      clearInterval(heartbeatTimer);
      heartbeatTimer = null;
    }
  }

  function clearReconnect() {
    if (reconnectTimer !== null) {
      clearTimeout(reconnectTimer);
      reconnectTimer = null;
    }
  }

  function connect() {
    manuallyClosed = false;
    clearReconnect();

    const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
    const socket = new WebSocket(`${protocol}//${window.location.host}${WS_PATH}`);
    ws.value = socket;

    socket.onopen = () => {
      if (ws.value !== socket) return;
      reconnectAttempts = 0;
      connected.value = true;
      addSystemMessage('已连接到服务器');

      clearHeartbeat();
      heartbeatTimer = setInterval(() => {
        if (socket.readyState === WebSocket.OPEN) {
          socket.send('{}');
        }
      }, HEARTBEAT_INTERVAL);
    };

    socket.onclose = () => {
      if (ws.value !== socket) return;
      connected.value = false;
      clearHeartbeat();
      handleDisconnect();
    };

    socket.onerror = () => {
      if (ws.value !== socket) return;
      console.error('WebSocket error');
      addErrorMessage('连接发生错误');
    };

    socket.onmessage = (event) => {
      if (ws.value !== socket) return;
      handleMessage(event.data);
    };
  }

  function disconnect() {
    manuallyClosed = true;
    clearHeartbeat();
    clearReconnect();

    const socket = ws.value;
    ws.value = null;
    if (socket && socket.readyState <= WebSocket.OPEN) {
      socket.close();
    }

    connected.value = false;
    port.value = null;
    portType.value = null;
    clients.clear();
    selectedClient.value = null;
  }

  function handleDisconnect() {
    port.value = null;
    portType.value = null;
    clients.clear();
    selectedClient.value = null;

    if (manuallyClosed) return;

    if (reconnectAttempts >= MAX_RECONNECT_ATTEMPTS) {
      addErrorMessage('无法连接到服务器，请刷新页面重试');
      return;
    }

    reconnectAttempts++;
    addSystemMessage(
      `连接断开，${RECONNECT_DELAY / 1000}秒后尝试重连 (${reconnectAttempts}/${MAX_RECONNECT_ATTEMPTS})`,
    );
    reconnectTimer = setTimeout(connect, RECONNECT_DELAY);
  }

  function handleMessage(raw: string) {
    let msg: WsMessage;
    try {
      msg = JSON.parse(raw) as WsMessage;
    } catch (error) {
      console.error('Failed to parse message:', error);
      return;
    }

    switch (msg.action) {
      case 'port':
        port.value = msg.port;
        portType.value = msg.type;
        addSystemMessage(`${msg.type.toUpperCase()}端口 ${msg.port} 已创建，等待设备连接...`);
        break;

      case 'port_closed':
        port.value = null;
        portType.value = null;
        clients.clear();
        selectedClient.value = null;
        addSystemMessage(`端口 ${msg.port} 已关闭`);
        break;

      case 'connected':
        clients.set(msg.client, {
          id: msg.client,
          addr: msg.addr,
          connectedAt: new Date(),
        });
        addSystemMessage(`设备 [${msg.client}] 已连接 (${msg.addr})`);
        break;

      case 'closed': {
        const existed = clients.delete(msg.client);
        if (selectedClient.value === msg.client) {
          selectedClient.value = null;
        }
        if (existed) {
          addSystemMessage(`设备 [${msg.client}] 已断开连接`);
        }
        break;
      }

      case 'data': {
        const byteCount = msg.hex ? msg.data.length / 2 : msg.data.length;
        stats.rxBytes += byteCount;
        addDataMessage(msg.client, msg.data, 'incoming', msg.hex);
        break;
      }

      case 'error':
        addErrorMessage(msg.msg);
        break;
    }
  }

  function createPort(type: PortType) {
    const socket = ws.value;
    if (!socket || socket.readyState !== WebSocket.OPEN) {
      addErrorMessage('未连接到服务器');
      return;
    }
    if (port.value !== null) {
      addErrorMessage(`${portType.value?.toUpperCase() ?? type.toUpperCase()}端口 ${port.value} 已存在`);
      return;
    }

    socket.send(JSON.stringify({ action: 'newp', type }));
  }

  function closePort() {
    const socket = ws.value;
    if (!socket || socket.readyState !== WebSocket.OPEN) {
      addErrorMessage('未连接到服务器');
      return;
    }
    if (port.value === null) {
      return;
    }

    socket.send(JSON.stringify({ action: 'closep' }));
  }

  function sendData(clientId: string, data: string, isHex: boolean) {
    const socket = ws.value;
    if (!socket || socket.readyState !== WebSocket.OPEN) {
      addErrorMessage('未连接到服务器');
      return false;
    }

    const hexData = isHex ? data.toLowerCase() : textToHex(data);

    socket.send(
      JSON.stringify({
        action: 'sendc',
        client: clientId,
        data: hexData,
        hex: true,
      }),
    );

    stats.txBytes += hexData.length / 2;
    addDataMessage(clientId, hexData, 'outgoing', true);

    return true;
  }

  function disconnectClient(clientId: string) {
    const socket = ws.value;
    if (!socket || socket.readyState !== WebSocket.OPEN) return;

    socket.send(
      JSON.stringify({
        action: 'closec',
        client: clientId,
      }),
    );
  }

  function addSystemMessage(text: string) {
    stats.messageCount++;
    messages.value.push({
      id: generateId(),
      type: 'system',
      data: text,
      timestamp: new Date(),
    });
  }

  function addDataMessage(
    clientId: string,
    data: string,
    type: 'incoming' | 'outgoing',
    hex: boolean,
  ) {
    stats.messageCount++;
    messages.value.push({
      id: generateId(),
      type,
      clientId,
      data,
      hex,
      timestamp: new Date(),
    });
  }

  function addErrorMessage(text: string) {
    stats.messageCount++;
    messages.value.push({
      id: generateId(),
      type: 'error',
      data: text,
      timestamp: new Date(),
    });
  }

  function clearMessages() {
    messages.value = [];
  }

  function selectClient(clientId: string | null) {
    selectedClient.value = clientId;
  }

  return {
    // State
    connected: readonly(connected),
    port: readonly(port),
    portType: readonly(portType),
    clients: readonly(clients),
    selectedClient: readonly(selectedClient),
    messages: readonly(messages),
    stats: readonly(stats),

    // Actions
    connect,
    disconnect,
    createPort,
    closePort,
    sendData,
    disconnectClient,
    clearMessages,
    selectClient,
  };
}
