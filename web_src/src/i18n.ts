import { ref } from 'vue';

export type Locale = 'zh' | 'en';

const STORAGE_KEY = 'net-test-locale';

const MESSAGES: Record<Locale, Record<string, string>> = {
  zh: {
    'app.title': '免费在线服务端测试 · TCP/UDP/TLS/WS · IPv6',
    'app.documentTitle': '免费在线服务端测试 | TCP/UDP/TLS/WS',
    'app.online': '在线',
    'app.offline': '离线',
    'lang.toggle': '切换语言 / Switch language',

    'panel.control': '控制面板',
    'panel.portTitle': '{type} 端口',
    'panel.closePort': '关闭端口',
    'panel.createTcp': '创建 TCP 端口',
    'panel.createUdp': '创建 UDP 端口',
    'panel.createTls': '创建 TLS 端口',
    'panel.createWs': '创建 WS 端口',
    'panel.createWss': '创建 WSS 端口',
    'panel.tlsNote': 'TLS 使用自签名证书，设备需关闭证书校验',

    'copy.port': '点击复制端口号',
    'copy.text': '点击复制',
    'copy.ipPort4': '点击复制 IPv4:端口',
    'copy.ipPort6': '点击复制 IPv6:端口',

    'devices.connected': '已连接设备',
    'devices.discovered': '已发现设备',
    'devices.remove': '移除设备',
    'devices.disconnect': '断开连接',
    'devices.empty': '暂无设备连接',

    'log.title': '日志信息',
    'log.clear': '清空日志',
    'log.rx': '接收',
    'log.tx': '发送',
    'log.system': '系统',
    'log.error': '错误',
    'log.welcomeTitle': 'TCP / UDP / TLS / WS 服务端测试',
    'log.welcomeSubtitle': '创建端口获取公网地址，让设备连上来',

    'send.title': '发送',
    'send.target': '目标设备',
    'send.broadcastOption': '广播到所有设备',
    'send.broadcastTag': '广播',
    'send.format': '数据格式',
    'send.hex': '十六进制',
    'send.text': '文本',
    'send.data': '数据',
    'send.button': '发送',
    'send.quick': '快速发送',

    'footer.author': 'by 晨旭 | 反馈问题: http://github.com/chenxuuu/net-test-server',
    'footer.messages': '消息:',
    'footer.rx': '接收:',
    'footer.tx': '发送:',

    'modal.title': '关闭端口',
    'modal.text': '确定关闭 {type} 端口 {port} 吗？关闭后已连接的设备会断开。',
    'modal.cancel': '取消',
    'modal.confirm': '确认关闭',

    'toast.noDevices': '暂无设备连接',
    'toast.inputData': '请输入要发送的数据',
    'toast.invalidHex': 'HEX 格式错误',
    'toast.copied': '已复制到剪贴板',

    'ws.connected': '已连接到服务器',
    'ws.connectError': '连接发生错误',
    'ws.reconnectFailed': '无法连接到服务器，请刷新页面重试',
    'ws.reconnecting': '连接断开，{delay} 秒后尝试重连 ({attempt}/{max})',
    'ws.portCreated': '{type} 端口 {port} 已创建，等待设备连接...',
    'ws.portClosed': '端口 {port} 已关闭',
    'ws.deviceConnected': '设备 [{client}] 已连接 ({addr})',
    'ws.deviceDisconnected': '设备 [{client}] 已断开连接',
    'ws.notConnected': '未连接到服务器',
    'ws.portExists': '{type} 端口 {port} 已存在',
  },
  en: {
    'app.title': 'Free Online Server Test · TCP/UDP/TLS/WS · IPv6',
    'app.documentTitle': 'Free Online Server Test | TCP/UDP/TLS/WS',
    'app.online': 'Online',
    'app.offline': 'Offline',
    'lang.toggle': 'Switch language / 切换语言',

    'panel.control': 'Control Panel',
    'panel.portTitle': '{type} Port',
    'panel.closePort': 'Close port',
    'panel.createTcp': 'Create TCP Port',
    'panel.createUdp': 'Create UDP Port',
    'panel.createTls': 'Create TLS Port',
    'panel.createWs': 'Create WS Port',
    'panel.createWss': 'Create WSS Port',
    'panel.tlsNote': 'TLS uses a self-signed certificate; disable certificate checks on the device',

    'copy.port': 'Click to copy port',
    'copy.text': 'Click to copy',
    'copy.ipPort4': 'Click to copy IPv4:port',
    'copy.ipPort6': 'Click to copy IPv6:port',

    'devices.connected': 'Connected Devices',
    'devices.discovered': 'Discovered Devices',
    'devices.remove': 'Remove device',
    'devices.disconnect': 'Disconnect',
    'devices.empty': 'No devices connected',

    'log.title': 'Message Log',
    'log.clear': 'Clear log',
    'log.rx': 'RX',
    'log.tx': 'TX',
    'log.system': 'SYS',
    'log.error': 'ERR',
    'log.welcomeTitle': 'TCP / UDP / TLS / WS Server Test',
    'log.welcomeSubtitle': 'Create a port to get a public address and let your device connect',

    'send.title': 'Send',
    'send.target': 'Target Device',
    'send.broadcastOption': 'Broadcast to all devices',
    'send.broadcastTag': 'ALL',
    'send.format': 'Data Format',
    'send.hex': 'HEX',
    'send.text': 'Text',
    'send.data': 'Data',
    'send.button': 'Send',
    'send.quick': 'Quick Send',

    'footer.author': 'by Chenxu | Issues: http://github.com/chenxuuu/net-test-server',
    'footer.messages': 'Messages:',
    'footer.rx': 'Received:',
    'footer.tx': 'Sent:',

    'modal.title': 'Close Port',
    'modal.text': 'Close {type} port {port}? Connected devices will be disconnected.',
    'modal.cancel': 'Cancel',
    'modal.confirm': 'Close Port',

    'toast.noDevices': 'No devices connected',
    'toast.inputData': 'Enter data to send',
    'toast.invalidHex': 'Invalid HEX format',
    'toast.copied': 'Copied to clipboard',

    'ws.connected': 'Connected to server',
    'ws.connectError': 'Connection error',
    'ws.reconnectFailed': 'Unable to connect to the server, please refresh the page',
    'ws.reconnecting': 'Disconnected, reconnecting in {delay}s ({attempt}/{max})',
    'ws.portCreated': '{type} port {port} created, waiting for device...',
    'ws.portClosed': 'Port {port} closed',
    'ws.deviceConnected': 'Device [{client}] connected ({addr})',
    'ws.deviceDisconnected': 'Device [{client}] disconnected',
    'ws.notConnected': 'Not connected to the server',
    'ws.portExists': '{type} port {port} already exists',
  },
};

function detectLocale(): Locale {
  try {
    const stored = localStorage.getItem(STORAGE_KEY);
    if (stored === 'zh' || stored === 'en') return stored;
  } catch {
    // localStorage 不可用时忽略
  }

  const languages = navigator.languages?.length ? navigator.languages : [navigator.language];
  const preferred = (languages[0] ?? '').toLowerCase();
  // 中文（含繁体）统一使用简体；其它语言默认英文
  return preferred.startsWith('zh') ? 'zh' : 'en';
}

export const locale = ref<Locale>(detectLocale());

export function t(key: string, params?: Record<string, string | number>): string {
  const dict = MESSAGES[locale.value] ?? MESSAGES.en;
  let text = dict[key] ?? MESSAGES.zh[key] ?? key;
  if (params) {
    for (const [name, value] of Object.entries(params)) {
      text = text.split('{' + name + '}').join(String(value));
    }
  }
  return text;
}

export function applyDocumentLocale() {
  document.documentElement.lang = locale.value === 'zh' ? 'zh-CN' : 'en';
  document.title = t('app.documentTitle');
}

export function setLocale(next: Locale) {
  locale.value = next;
  try {
    localStorage.setItem(STORAGE_KEY, next);
  } catch {
    // 忽略存储失败
  }
  applyDocumentLocale();
}

export function toggleLocale() {
  setLocale(locale.value === 'zh' ? 'en' : 'zh');
}
