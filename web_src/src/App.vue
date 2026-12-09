<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted, nextTick, watch } from 'vue';
import { useWebSocket } from './composables/useWebSocket';
import { formatHex, hexToText, isValidHex, formatBytes, formatTime, copyToClipboard } from './utils';
import { SERVER_IPV4, SERVER_IPV6, WSS_DOMAIN } from './config';
import { locale, t, toggleLocale, applyDocumentLocale } from './i18n';

// WebSocket连接
const {
  connected,
  port,
  portType,
  clients,
  selectedClient,
  messages,
  stats,
  connect,
  disconnect,
  createPort,
  closePort,
  sendData,
  sendBroadcast,
  disconnectClient,
  clearMessages,
  selectClient,
} = useWebSocket();

// 发送表单
const sendInput = ref('');
const dataFormat = ref<'hex' | 'text'>('hex');
const messageContainerRef = ref<HTMLElement | null>(null);

// 显示模式: 默认 ASCII
const displayMode = ref<'hex' | 'ascii'>('ascii');

const portLabel = computed(() => {
  switch (portType.value) {
    case 'udp':
      return 'UDP';
    case 'tls':
      return 'TLS';
    case 'ws':
      return 'WS';
    case 'wss':
      return 'WSS';
    default:
      return 'TCP';
  }
});

// WS / WSS 端口的设备连接地址，点击即可复制
const deviceLinks = computed(() => {
  if (port.value === null) return [];
  if (portType.value === 'ws') {
    return [
      { label: 'WS', url: `ws://${SERVER_IPV4}:${port.value}/` },
      { label: 'WS', url: `ws://[${SERVER_IPV6}]:${port.value}/` },
    ];
  }
  if (portType.value === 'wss') {
    return [{ label: 'WSS', url: `wss://${WSS_DOMAIN}:${port.value}/` }];
  }
  return [];
});

// 关闭端口确认弹窗
const showCloseConfirm = ref(false);

function requestClosePort() {
  showCloseConfirm.value = true;
}

function cancelClosePort() {
  showCloseConfirm.value = false;
}

function confirmClosePort() {
  showCloseConfirm.value = false;
  closePort();
}

// 当前时间，跟随界面语言
function formatClock() {
  return new Date().toLocaleTimeString(locale.value === 'zh' ? 'zh-CN' : 'en-US');
}
const currentTime = ref(formatClock());

// 计算属性
const clientArray = computed(() => Array.from(clients.values()));

// 处理发送：未选择设备时广播给所有设备
function handleSend() {
  if (clientArray.value.length === 0) {
    showToast('warning', t('toast.noDevices'));
    return;
  }

  const data = sendInput.value.trim();
  if (!data) {
    showToast('warning', t('toast.inputData'));
    return;
  }

  const isHex = dataFormat.value === 'hex';
  let payload = data;

  if (isHex) {
    const cleanHex = data.replace(/\s/g, '');
    if (!isValidHex(cleanHex)) {
      showToast('error', t('toast.invalidHex'));
      return;
    }
    payload = cleanHex;
  }

  const target = selectedClient.value;
  const sent = target ? sendData(target, payload, isHex) : sendBroadcast(payload, isHex);
  if (sent) {
    sendInput.value = '';
  }
}

// 快捷发送
function quickSend(hex: string) {
  sendInput.value = hex;
  dataFormat.value = 'hex';
}

// 复制到剪贴板
async function copyText(text: string) {
  if (await copyToClipboard(text)) {
    showToast('success', t('toast.copied'));
  }
}

// Toast 通知
interface Toast {
  id: number;
  type: 'success' | 'error' | 'warning' | 'info';
  message: string;
  hiding?: boolean;
}
const toasts = ref<Toast[]>([]);
let toastId = 0;

function showToast(type: Toast['type'], message: string) {
  const id = ++toastId;
  toasts.value.push({ id, type, message });
  
  setTimeout(() => {
    const toast = toasts.value.find(t => t.id === id);
    if (toast) toast.hiding = true;
    setTimeout(() => {
      toasts.value = toasts.value.filter(t => t.id !== id);
    }, 200);
  }, 3000);
}

// 自动滚动到底部
watch(messages, () => {
  nextTick(() => {
    if (messageContainerRef.value) {
      messageContainerRef.value.scrollTop = messageContainerRef.value.scrollHeight;
    }
  });
}, { deep: true });

// 时钟更新
let clockInterval: number;
onMounted(() => {
  applyDocumentLocale();
  connect();
  clockInterval = window.setInterval(() => {
    currentTime.value = formatClock();
  }, 1000);
});

watch(locale, () => {
  currentTime.value = formatClock();
});

onUnmounted(() => {
  clearInterval(clockInterval);
  disconnect();
});
</script>

<template>
  <div class="app">
    <!-- Header -->
    <header class="header">
      <div class="header-content">
        <div class="logo">
          <svg class="logo-icon" viewBox="0 0 24 24" fill="none">
            <rect x="2" y="3" width="20" height="14" rx="2" stroke="currentColor" stroke-width="2"/>
            <path d="M8 21H16" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
            <path d="M12 17V21" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
            <circle cx="12" cy="10" r="3" stroke="currentColor" stroke-width="2"/>
          </svg>
          <span class="logo-text">{{ t('app.title') }}</span>
        </div>
        
        <div class="header-actions">
          <button class="lang-toggle" @click="toggleLocale" :title="t('lang.toggle')">
            {{ locale === 'zh' ? 'EN' : '中文' }}
          </button>
          <div class="status-indicator" :class="{ connected }">
            <div class="status-led"></div>
            <span class="status-text">{{ connected ? t('app.online') : t('app.offline') }}</span>
          </div>
        </div>
      </div>
    </header>

    <!-- Main -->
    <main class="main">
      <!-- Left Sidebar - Connection -->
      <aside class="sidebar">
        <div class="panel">
          <div class="panel-header">
              <h2 class="panel-title">
              <svg class="icon" viewBox="0 0 24 24" fill="none">
                <path d="M22 12H18L15 21L9 3L6 12H2" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>
              </svg>
                {{ t('panel.control') }}
            </h2>
          </div>
          
          <div class="panel-content">
            <!-- Port Module -->
            <div v-if="port" class="port-module">
              <div class="port-module-header">
                <span class="port-module-title">{{ t('panel.portTitle', { type: portLabel }) }}</span>
                <div class="port-module-status">
                  <div class="port-module-led"></div>
                  <button
                    class="btn btn-danger btn-sm"
                    @click="requestClosePort"
                    :title="t('panel.closePort')"
                  >
                    <svg class="icon-sm" viewBox="0 0 24 24" fill="none">
                      <path d="M18 6L6 18M6 6L18 18" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
                    </svg>
                  </button>
                </div>
              </div>
              <div class="port-module-body">
                <div class="port-display">
                  <div class="port-number copyable" @click="copyText(String(port))" :title="t('copy.port')">{{ port }}</div>
                </div>
                <div class="port-addresses">
                  <div class="port-address" @click="copyText(SERVER_IPV4)" :title="t('copy.text')">
                    <span class="addr-label">IPv4</span>
                    <span class="addr-value">{{ SERVER_IPV4 }}</span>
                    <svg class="copy-icon" viewBox="0 0 24 24" fill="none">
                      <rect x="9" y="9" width="13" height="13" rx="2" stroke="currentColor" stroke-width="2"/>
                      <path d="M5 15H4C2.89543 15 2 14.1046 2 13V4C2 2.89543 2.89543 2 4 2H13C14.1046 2 15 2.89543 15 4V5" stroke="currentColor" stroke-width="2"/>
                    </svg>
                  </div>
                  <div class="port-address" @click="copyText(SERVER_IPV6)" :title="t('copy.text')">
                    <span class="addr-label">IPv6</span>
                    <span class="addr-value">{{ SERVER_IPV6 }}</span>
                    <svg class="copy-icon" viewBox="0 0 24 24" fill="none">
                      <rect x="9" y="9" width="13" height="13" rx="2" stroke="currentColor" stroke-width="2"/>
                      <path d="M5 15H4C2.89543 15 2 14.1046 2 13V4C2 2.89543 2.89543 2 4 2H13C14.1046 2 15 2.89543 15 4V5" stroke="currentColor" stroke-width="2"/>
                    </svg>
                  </div>
                  <div
                    class="port-address ws-link"
                    @click="copyText(SERVER_IPV4 + ':' + port)"
                    :title="t('copy.ipPort4')"
                  >
                    <span class="addr-label">IPv4:PORT</span>
                    <span class="addr-value">{{ SERVER_IPV4 }}:{{ port }}</span>
                    <svg class="copy-icon" viewBox="0 0 24 24" fill="none">
                      <rect x="9" y="9" width="13" height="13" rx="2" stroke="currentColor" stroke-width="2"/>
                      <path d="M5 15H4C2.89543 15 2 14.1046 2 13V4C2 2.89543 2.89543 2 4 2H13C14.1046 2 15 2.89543 15 4V5" stroke="currentColor" stroke-width="2"/>
                    </svg>
                  </div>
                  <div
                    class="port-address ws-link"
                    @click="copyText('[' + SERVER_IPV6 + ']:' + port)"
                    :title="t('copy.ipPort6')"
                  >
                    <span class="addr-label">IPv6:PORT</span>
                    <span class="addr-value">[{{ SERVER_IPV6 }}]:{{ port }}</span>
                    <svg class="copy-icon" viewBox="0 0 24 24" fill="none">
                      <rect x="9" y="9" width="13" height="13" rx="2" stroke="currentColor" stroke-width="2"/>
                      <path d="M5 15H4C2.89543 15 2 14.1046 2 13V4C2 2.89543 2.89543 2 4 2H13C14.1046 2 15 2.89543 15 4V5" stroke="currentColor" stroke-width="2"/>
                    </svg>
                  </div>
                </div>
                <p v-if="portType === 'tls'" class="port-note">
                  {{ t('panel.tlsNote') }}
                </p>
                <div v-if="deviceLinks.length" class="port-addresses ws-links">
                  <div
                    v-for="link in deviceLinks"
                    :key="link.url"
                    class="port-address ws-link"
                    @click="copyText(link.url)"
                    :title="t('copy.text')"
                  >
                    <span class="addr-label">{{ link.label }}</span>
                    <span class="addr-value">{{ link.url }}</span>
                    <svg class="copy-icon" viewBox="0 0 24 24" fill="none">
                      <rect x="9" y="9" width="13" height="13" rx="2" stroke="currentColor" stroke-width="2"/>
                      <path d="M5 15H4C2.89543 15 2 14.1046 2 13V4C2 2.89543 2.89543 2 4 2H13C14.1046 2 15 2.89543 15 4V5" stroke="currentColor" stroke-width="2"/>
                    </svg>
                  </div>
                </div>
              </div>
            </div>
            
            <!-- Create Port Buttons -->
            <div
              v-else
              style="display: flex; flex-direction: column; gap: var(--space-2);"
            >
              <button
                class="btn btn-primary btn-block"
                @click="createPort('tcp')"
                :disabled="!connected"
              >
                <svg class="icon" viewBox="0 0 24 24" fill="none">
                  <circle cx="12" cy="12" r="10" stroke="currentColor" stroke-width="2"/>
                  <path d="M12 8V16M8 12H16" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
                </svg>
                {{ t('panel.createTcp') }}
              </button>
              <button
                class="btn btn-primary btn-block"
                @click="createPort('udp')"
                :disabled="!connected"
              >
                <svg class="icon" viewBox="0 0 24 24" fill="none">
                  <circle cx="12" cy="12" r="10" stroke="currentColor" stroke-width="2"/>
                  <path d="M12 8V16M8 12H16" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
                </svg>
                {{ t('panel.createUdp') }}
              </button>
              <button
                class="btn btn-primary btn-block"
                @click="createPort('tls')"
                :disabled="!connected"
              >
                <svg class="icon" viewBox="0 0 24 24" fill="none">
                  <circle cx="12" cy="12" r="10" stroke="currentColor" stroke-width="2"/>
                  <path d="M12 8V16M8 12H16" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
                </svg>
                {{ t('panel.createTls') }}
              </button>
              <button
                class="btn btn-primary btn-block"
                @click="createPort('ws')"
                :disabled="!connected"
              >
                <svg class="icon" viewBox="0 0 24 24" fill="none">
                  <circle cx="12" cy="12" r="10" stroke="currentColor" stroke-width="2"/>
                  <path d="M12 8V16M8 12H16" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
                </svg>
                {{ t('panel.createWs') }}
              </button>
              <button
                class="btn btn-primary btn-block"
                @click="createPort('wss')"
                :disabled="!connected"
              >
                <svg class="icon" viewBox="0 0 24 24" fill="none">
                  <circle cx="12" cy="12" r="10" stroke="currentColor" stroke-width="2"/>
                  <path d="M12 8V16M8 12H16" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
                </svg>
                {{ t('panel.createWss') }}
              </button>
            </div>

            <!-- Client List -->
            <div class="client-section">
              <div class="section-header">
                <span class="section-title">{{ portType === 'udp' ? t('devices.discovered') : t('devices.connected') }}</span>
                <span class="client-count">{{ clientArray.length }}</span>
              </div>
              
              <div class="client-list">
                <template v-if="clientArray.length > 0">
                  <div 
                    v-for="client in clientArray" 
                    :key="client.id"
                    class="client-item"
                    :class="{ selected: selectedClient === client.id }"
                    @click="selectClient(client.id)"
                  >
                    <div class="client-info">
                      <span class="client-id">{{ client.id }}</span>
                      <span class="client-addr">{{ client.addr }}</span>
                    </div>
                    <button 
                      class="btn btn-danger btn-sm" 
                      @click.stop="disconnectClient(client.id)"
                      :title="portType === 'udp' ? t('devices.remove') : t('devices.disconnect')"
                    >
                      <svg class="icon-sm" viewBox="0 0 24 24" fill="none">
                        <path d="M18 6L6 18M6 6L18 18" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
                      </svg>
                    </button>
                  </div>
                </template>
                
                <div v-else class="empty-state">
                  <svg class="empty-icon" viewBox="0 0 24 24" fill="none">
                    <path d="M17 21V19C17 16.79 15.21 15 13 15H5C2.79 15 1 16.79 1 19V21" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
                    <circle cx="9" cy="7" r="4" stroke="currentColor" stroke-width="2"/>
                    <path d="M23 21V19C23 17.14 21.73 15.57 20 15.13" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
                    <path d="M16 3.13C17.73 3.57 19 5.14 19 7C19 8.86 17.73 10.43 16 10.87" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
                  </svg>
                  <p class="empty-text">{{ t('devices.empty') }}</p>
                </div>
              </div>
            </div>
          </div>
        </div>
      </aside>

      <!-- Content - Message Log -->
      <section class="content">
        <div class="panel message-panel">
          <div class="panel-header">
            <h2 class="panel-title">
              <svg class="icon" viewBox="0 0 24 24" fill="none">
                <path d="M21 15C21 15.53 20.79 16.04 20.41 16.41C20.04 16.79 19.53 17 19 17H7L3 21V5C3 4.47 3.21 3.96 3.59 3.59C3.96 3.21 4.47 3 5 3H19C19.53 3 20.04 3.21 20.41 3.59C20.79 3.96 21 4.47 21 5V15Z" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>
              </svg>
              {{ t('log.title') }}
            </h2>
            <div style="display: flex; gap: 8px; align-items: center;">
              <!-- 显示模式切换 -->
              <div class="display-mode-toggle">
                <button 
                  class="display-mode-btn" 
                  :class="{ active: displayMode === 'hex' }"
                  @click="displayMode = 'hex'"
                >HEX</button>
                <button 
                  class="display-mode-btn" 
                  :class="{ active: displayMode === 'ascii' }"
                  @click="displayMode = 'ascii'"
                >ASCII</button>
              </div>
              <button class="btn btn-ghost btn-sm" @click="clearMessages" :title="t('log.clear')">
                <svg class="icon-sm" viewBox="0 0 24 24" fill="none">
                  <path d="M3 6H21M19 6V20C19 21.1 18.1 22 17 22H7C5.9 22 5 21.1 5 20V6M8 6V4C8 2.9 8.9 2 10 2H14C15.1 2 16 2.9 16 4V6" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>
                </svg>
              </button>
            </div>
          </div>
          
          <div class="message-container" ref="messageContainerRef">
            <template v-if="messages.length > 0">
              <div 
                v-for="msg in messages" 
                :key="msg.id" 
                class="message-item"
                :class="msg.type"
              >
                <div class="message-header">
                  <div class="message-tag">
                    <span class="message-type">
                      {{ msg.type === 'incoming' ? t('log.rx') : msg.type === 'outgoing' ? t('log.tx') : msg.type === 'system' ? t('log.system') : t('log.error') }}
                    </span>
                    <span v-if="msg.clientId" class="message-client">[{{ msg.clientId === 'ALL' ? t('send.broadcastTag') : msg.clientId }}]</span>
                  </div>
                  <span class="message-time">{{ formatTime(msg.timestamp) }}</span>
                </div>
                <!-- HEX/ASCII 根据模式显示 -->
                <template v-if="msg.hex">
                  <div v-if="displayMode === 'hex'" class="message-content hex">
                    {{ formatHex(msg.data) }}
                  </div>
                  <div v-else class="message-content">
                    {{ hexToText(msg.data) }}
                  </div>
                </template>
                <template v-else>
                  <div class="message-content">{{ msg.data }}</div>
                </template>
              </div>
            </template>
            
            <div v-else class="welcome-screen">
              <svg class="welcome-icon" viewBox="0 0 24 24" fill="none">
                <rect x="2" y="3" width="20" height="14" rx="2" stroke="currentColor" stroke-width="2"/>
                <path d="M8 21H16" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
                <path d="M12 17V21" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
                <path d="M7 8L10 11L7 14" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>
                <path d="M12 14H17" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
              </svg>
              <h3 class="welcome-title">{{ t('log.welcomeTitle') }}</h3>
              <p class="welcome-subtitle">{{ t('log.welcomeSubtitle') }}</p>
            </div>
          </div>
        </div>
      </section>

      <!-- Right Sidebar - Send -->
      <aside class="sidebar sidebar-right">
        <div class="panel">
          <div class="panel-header">
            <h2 class="panel-title">
              <svg class="icon" viewBox="0 0 24 24" fill="none">
                <path d="M22 2L11 13" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>
                <path d="M22 2L15 22L11 13L2 9L22 2Z" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>
              </svg>
              {{ t('send.title') }}
            </h2>
          </div>
          
          <div class="panel-content">
            <div class="send-form">
              <div class="form-group">
                <label class="form-label">{{ t('send.target') }}</label>
                <select 
                  class="form-select" 
                  :value="selectedClient || ''"
                  @change="selectClient(($event.target as HTMLSelectElement).value || null)"
                >
                  <option value="">{{ t('send.broadcastOption') }}</option>
                  <option 
                    v-for="client in clientArray" 
                    :key="client.id" 
                    :value="client.id"
                  >
                    {{ client.id }} ({{ client.addr }})
                  </option>
                </select>
              </div>
              
              <div class="form-group">
                <label class="form-label">{{ t('send.format') }}</label>
                <div class="radio-group">
                  <label class="radio-item">
                    <input type="radio" v-model="dataFormat" value="hex">
                    <span class="radio-label">{{ t('send.hex') }}</span>
                  </label>
                  <label class="radio-item">
                    <input type="radio" v-model="dataFormat" value="text">
                    <span class="radio-label">{{ t('send.text') }}</span>
                  </label>
                </div>
              </div>
              
              <div class="form-group">
                <label class="form-label">{{ t('send.data') }}</label>
                <textarea 
                  class="form-textarea" 
                  v-model="sendInput"
                  :placeholder="dataFormat === 'hex' ? 'HEX: 48 65 6C 6C 6F' : 'TEXT: Hello'"
                  @keydown.ctrl.enter="handleSend"
                ></textarea>
              </div>
              
              <button class="btn btn-success btn-block" @click="handleSend" :disabled="!connected || clientArray.length === 0">
                <svg class="icon" viewBox="0 0 24 24" fill="none">
                  <path d="M22 2L11 13" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>
                  <path d="M22 2L15 22L11 13L2 9L22 2Z" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>
                </svg>
                {{ t('send.button') }}
              </button>
            </div>
            
            <div class="quick-send">
              <div class="section-header">
                <span class="section-title">{{ t('send.quick') }}</span>
              </div>
              <div class="quick-buttons">
                <button class="btn btn-sm" @click="quickSend('48656c6c6f')">Hello</button>
                <button class="btn btn-sm" @click="quickSend('0d0a')">CRLF</button>
                <button class="btn btn-sm" @click="quickSend('00')">NULL</button>
                <button class="btn btn-sm" @click="quickSend('ff')">0xFF</button>
                <button class="btn btn-sm" @click="quickSend('414243')">ABC</button>
              </div>
            </div>
          </div>
        </div>
      </aside>
    </main>

    <!-- Footer -->
    <footer class="footer">
      <div class="footer-content">
        <div class="footer-item">
          <svg class="icon" viewBox="0 0 24 24" fill="none">
            <circle cx="12" cy="12" r="10" stroke="currentColor" stroke-width="2"/>
            <path d="M12 6V12L16 14" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
          </svg>
          {{ currentTime }}
        </div>
        <div class="footer-item">
          {{ t('footer.author') }}
        </div>
        
        <div class="footer-stats">
          <span class="footer-item">
            <span class="stat-label">{{ t('footer.messages') }}</span>
            <span class="stat-value">{{ stats.messageCount }}</span>
          </span>
          <span class="footer-item">
            <span class="stat-label">{{ t('footer.rx') }}</span>
            <span class="stat-value">{{ formatBytes(stats.rxBytes) }}</span>
          </span>
          <span class="footer-item">
            <span class="stat-label">{{ t('footer.tx') }}</span>
            <span class="stat-value">{{ formatBytes(stats.txBytes) }}</span>
          </span>
        </div>
      </div>
    </footer>

    <!-- Toast Container -->
    <div class="toast-container">
      <div 
        v-for="toast in toasts" 
        :key="toast.id" 
        class="toast"
        :class="[toast.type, { hiding: toast.hiding }]"
      >
        <svg class="toast-icon" viewBox="0 0 24 24" fill="none">
          <template v-if="toast.type === 'success'">
            <path d="M22 11.08V12C22 17.52 17.52 22 12 22C6.48 22 2 17.52 2 12C2 6.48 6.48 2 12 2C13.28 2 14.5 2.26 15.64 2.74" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
            <path d="M22 4L12 14.01L9 11.01" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>
          </template>
          <template v-else-if="toast.type === 'error'">
            <circle cx="12" cy="12" r="10" stroke="currentColor" stroke-width="2"/>
            <path d="M15 9L9 15M9 9L15 15" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
          </template>
          <template v-else-if="toast.type === 'warning'">
            <path d="M10.29 3.86L1.82 18C1.64 18.3 1.55 18.65 1.55 19C1.55 20.1 2.45 21 3.55 21H20.45C21.55 21 22.45 20.1 22.45 19C22.45 18.65 22.36 18.3 22.18 18L13.71 3.86C13.15 2.85 11.85 2.85 10.29 3.86Z" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>
            <path d="M12 9V13M12 17H12.01" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
          </template>
          <template v-else>
            <circle cx="12" cy="12" r="10" stroke="currentColor" stroke-width="2"/>
            <path d="M12 16V12M12 8H12.01" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
          </template>
        </svg>
        <span class="toast-message">{{ toast.message }}</span>
      </div>
    </div>

    <!-- Close Port Confirm -->
    <div v-if="showCloseConfirm" class="modal-overlay" @click.self="cancelClosePort">
      <div class="modal">
        <h3 class="modal-title">{{ t('modal.title') }}</h3>
        <p class="modal-text">
          {{ t('modal.text', { type: portLabel, port: port ?? '' }) }}
        </p>
        <div class="modal-actions">
          <button class="btn btn-ghost" @click="cancelClosePort">{{ t('modal.cancel') }}</button>
          <button class="btn btn-danger" @click="confirmClosePort">{{ t('modal.confirm') }}</button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
/* Component-specific styles if needed */
</style>
