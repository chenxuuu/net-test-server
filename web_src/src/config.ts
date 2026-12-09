/**
 * 全局配置
 *
 * 服务器公网地址是固定的，设备端直接连接这里展示的地址；
 * 不做任何自动获取（不需要查询本机网卡或外网 IP）。
 */

/** 用于设备连接的服务器 IPv4 地址 */
export const SERVER_IPV4 = '152.70.80.204';

/** 用于设备连接的服务器 IPv6 地址 */
export const SERVER_IPV6 = '2603:c023:1:5fcc:c028:8ed:49a7:6e08';

/** WSS 使用的域名，证书由该域名签发，设备连接时使用 */
export const WSS_DOMAIN = 'wss.luatos.org';

/** WebSocket 接口路径，需与后端路由保持一致（src/main.rs） */
export const WS_PATH = '/ws/netlab';

/** 心跳间隔（毫秒）。发送空对象即可，服务端会忽略没有 action 的消息 */
export const HEARTBEAT_INTERVAL = 30_000;

/** 断线重连间隔（毫秒） */
export const RECONNECT_DELAY = 2_000;

/** 最大重连次数 */
export const MAX_RECONNECT_ATTEMPTS = 5;
