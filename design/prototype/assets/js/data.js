/* 静匣 StillVault · 原型数据
   仅为演示数据，全部为虚构凭据，禁止用于真实环境。 */
'use strict';

var VAULT_PATH = 'C:\\Users\\Zhang Wei\\Documents\\StillVault\\vault.svvault';

var SEED = {
  vault: {
    name: '我的密码库',
    path: VAULT_PATH,
    schemaVersion: 3,
    createdAt: '2026-03-14 21:08',
    updatedAt: '2026-12-23 09:41',
    size: '412 KB'
  },
  systems: [
    {
      id: 'sys-orderdb', name: '订单库 MySQL', type: '数据库',
      notes: '核心交易库。结构变更与账号授权需先走 DBA 审批，生产账号禁止用于本地联调。',
      envs: [
        {
          id: 'env-orderdb-prod', name: '生产', preset: '生产', host: 'db-prod.orders.internal:3306',
          notes: '主库，仅内网白名单可连。', accounts: [
            { id: 'acc-1', username: 'app_rw', role: '应用读写 · 订单服务使用', password: 'Jh4$wP8^nB3&yF6c', url: 'db-prod.orders.internal', port: '3306', notes: '订单服务专用。连接池上限 80，变更需通知 DBA。', updated: '2026-11-02' },
            { id: 'acc-2', username: 'app_ro', role: '只读 · 报表与数据核对', password: 'Tq7#vL2!mR9@xK4w', url: 'db-prod.orders.internal', port: '3306', notes: '只读账号，用于报表与对账，禁止执行写操作。', updated: '2026-11-02' },
            { id: 'acc-3', username: 'dba_ops', role: '运维应急 · 值守使用', password: 'Zx9!kD5@qW2#sM7v', url: 'db-prod.orders.internal', port: '3306', notes: '仅大促值守期间启用，用完立即改密。', updated: '2026-10-18' }
          ]
        },
        {
          id: 'env-orderdb-test', name: '测试', preset: '测试', host: 'db-test.orders.internal:3306',
          notes: '每周一从生产脱敏重建。', accounts: [
            { id: 'acc-4', username: 'root', role: '本地联调重置用', password: 'test#2026Root', url: 'db-test.orders.internal', port: '3306', notes: '测试库 root，每周一会被重建覆盖。', updated: '2026-09-27' },
            { id: 'acc-5', username: 'qa_reader', role: '回归测试只读', password: 'qa_Read!2026', url: 'db-test.orders.internal', port: '3306', notes: '测试组共用，季度轮换。', updated: '2026-08-15' }
          ]
        },
        {
          id: 'env-orderdb-dev', name: '开发', preset: '开发', host: '127.0.0.1:3306',
          notes: '', accounts: [
            { id: 'acc-6', username: 'dev_local', role: '开发机默认实例', password: 'dev_local_2026', url: '127.0.0.1', port: '3306', notes: '本机 Docker 实例，无敏感数据。', updated: '2026-06-03' }
          ]
        }
      ]
    },
    {
      id: 'sys-webadmin', name: '官网后台', type: '网站',
      notes: '对外官网内容管理。发布操作需双人复核。',
      envs: [
        {
          id: 'env-web-prod', name: '生产', preset: '生产', host: 'https://admin.stillvault.cn',
          notes: '', accounts: [
            { id: 'acc-7', username: 'admin@stillvault.cn', role: '主管理员', password: 'Wm6!tR3#pL8@nQ5z', url: 'https://admin.stillvault.cn', port: '', notes: '绑定安全密钥作为第二因素；仅办公网可登录。', updated: '2026-12-01' },
            { id: 'acc-8', username: 'editor', role: '内容编辑 · 仅发布权限', password: 'Ed1tor#2026!sv', url: 'https://admin.stillvault.cn', port: '', notes: '', updated: '2026-07-19' }
          ]
        },
        {
          id: 'env-web-pre', name: '预发', preset: '预发', host: 'https://staging.stillvault.cn',
          notes: '与生产同构，发布前验证。', accounts: [
            { id: 'acc-9', username: 'admin_staging', role: '预发管理员', password: 'Stg#Adm1n2026', url: 'https://staging.stillvault.cn', port: '', notes: '预发环境，数据每周清空。', updated: '2026-11-24' }
          ]
        }
      ]
    },
    {
      id: 'sys-bastion', name: '跳板机 10.0.8.21', type: '服务器',
      notes: '生产内网入口，仅公司出口 IP 可连，登录后需二次验证。',
      envs: [
        {
          id: 'env-bastion-prod', name: '生产', preset: '生产', host: '10.0.8.21:22',
          notes: '', accounts: [
            { id: 'acc-10', username: 'ops', role: '日常运维', password: 'Ops!Bast1on#26', url: '10.0.8.21', port: '22', notes: '密钥登录为主，此密码用于控制台救援。', updated: '2026-05-11' },
            { id: 'acc-11', username: 'deploy', role: '发布专用', password: 'Dpl0y@2026#sv', url: '10.0.8.21', port: '22', notes: 'CI 发布账号，仅允许执行发布脚本。', updated: '2026-10-08' }
          ]
        }
      ]
    },
    {
      id: 'sys-nas', name: 'NAS 文件库', type: '公共盘·NAS',
      notes: '家庭照片与工作备份。每季度做一次恢复演练。',
      envs: [
        {
          id: 'env-nas-prod', name: '生产', preset: '生产', host: 'smb://192.168.1.20/backup',
          notes: '', accounts: [
            { id: 'acc-12', username: 'family_admin', role: '管理员', password: 'Nas@Fam1ly2026', url: 'smb://192.168.1.20', port: '', notes: '仅家庭内网可访问。', updated: '2026-04-22' },
            { id: 'acc-13', username: 'backup_robot', role: '自动备份任务', password: 'Bk!r0b0t#2026', url: 'smb://192.168.1.20/backup', port: '', notes: '备份脚本使用，只有写权限。', updated: '2026-04-22' }
          ]
        }
      ]
    },
    {
      id: 'sys-finance', name: '财务客户端', type: '软件',
      notes: '本地财务软件，仅办公室台式机安装。',
      envs: [
        {
          id: 'env-fin-prod', name: '生产', preset: '生产', host: '',
          notes: '', accounts: [
            { id: 'acc-14', username: 'zhangwei0881', role: '个人账号 · 工号 0881', password: 'Fin@2026#zw', url: '', port: '', notes: '客户端登录账号，忘记需联系行政重置。', updated: '2026-02-09' }
          ]
        }
      ]
    },
    {
      id: 'sys-oss', name: '对象存储控制台', type: '网站',
      notes: '静态资源与归档备份桶。',
      envs: [
        {
          id: 'env-oss-prod', name: '生产', preset: '生产', host: 'https://console.oss.internal',
          notes: '', accounts: [
            { id: 'acc-15', username: 'sv-backup', role: '备份桶读写', password: 'Oss!Bk2026#key', url: 'https://console.oss.internal', port: '', notes: '仅允许备份桶前缀 /daily 读写。', updated: '2026-11-30' },
            { id: 'acc-16', username: 'sv-archive', role: '归档桶只读', password: 'Oss!Ar2026#key', url: 'https://console.oss.internal', port: '', notes: '', updated: '2026-11-30' }
          ]
        }
      ]
    },
    {
      id: 'sys-gitlab', name: '企业 GitLab', type: '网站',
      notes: '内部代码托管，仅办公网与 VPN 可访问。',
      envs: [
        {
          id: 'env-gitlab-prod', name: '生产', preset: '生产', host: 'https://git.internal',
          notes: '', accounts: [
            { id: 'acc-17', username: 'zhangwei', role: '个人账号 · 开发者', password: 'Git!ZW2026#lab', url: 'https://git.internal', port: '', notes: '已开启两步验证，恢复码在离线保险箱。', updated: '2026-12-08' }
          ]
        }
      ]
    },
    {
      id: 'sys-redis', name: '缓存 Redis', type: '数据库',
      notes: '会话与热点数据缓存，禁止存放持久化业务数据。',
      envs: [
        {
          id: 'env-redis-prod', name: '生产', preset: '生产', host: 'redis-prod.internal:6379',
          notes: '', accounts: [
            { id: 'acc-18', username: 'cache_admin', role: '运维管理', password: 'Rd!Adm1n2026', url: 'redis-prod.internal', port: '6379', notes: '仅允许从跳板机连接。', updated: '2026-10-18' }
          ]
        },
        {
          id: 'env-redis-test', name: '测试', preset: '测试', host: 'redis-test.internal:6379',
          notes: '', accounts: [
            { id: 'acc-19', username: 'cache_test', role: '测试环境读写', password: 'Rd!Test2026', url: 'redis-test.internal', port: '6379', notes: '', updated: '2026-10-18' }
          ]
        }
      ]
    },
    {
      id: 'sys-vpn', name: '公司 VPN', type: '其他',
      notes: '远程接入内网，账号与域账号一致。',
      envs: [
        {
          id: 'env-vpn-prod', name: '生产', preset: '生产', host: 'vpn.company.internal',
          notes: '', accounts: [
            { id: 'acc-20', username: 'zhangwei.ops', role: '个人账号 · 运维', password: 'Vpn@ZW2026#ops', url: 'vpn.company.internal', port: '', notes: '仅限公司配发的笔记本使用。', updated: '2026-08-30' }
          ]
        }
      ]
    },
    {
      id: 'sys-portal', name: '客户门户', type: '网站',
      notes: '外部客户自助门户，工单与账单查询。',
      envs: [
        {
          id: 'env-portal-prod', name: '生产', preset: '生产', host: 'https://portal.stillvault.cn',
          notes: '', accounts: [
            { id: 'acc-21', username: 'support', role: '客服共用 · 只读工单', password: 'Sup!Port2026', url: 'https://portal.stillvault.cn', port: '', notes: '客服组三人共用，季度轮换。', updated: '2026-09-14' }
          ]
        },
        {
          id: 'env-portal-pre', name: '预发', preset: '预发', host: 'https://portal-staging.stillvault.cn',
          notes: '', accounts: [
            { id: 'acc-22', username: 'demo', role: '演示账号', password: 'Demo!Portal26', url: 'https://portal-staging.stillvault.cn', port: '', notes: '', updated: '2026-09-14' }
          ]
        }
      ]
    }
  ]
};

var SYSTEM_TYPES = [
  { name: '软件', icon: 'app' },
  { name: '数据库', icon: 'database' },
  { name: '网站', icon: 'globe' },
  { name: '服务器', icon: 'server' },
  { name: '公共盘·NAS', icon: 'drive' },
  { name: '其他', icon: 'box' }
];

var ENV_PRESETS = [
  { name: '生产', icon: 'shield', cls: 'prod' },
  { name: '测试', icon: 'flask', cls: 'test' },
  { name: '开发', icon: 'code', cls: 'dev' },
  { name: '预发', icon: 'flag', cls: 'pre' },
  { name: '自定义', icon: 'folder', cls: 'custom' }
];

var BACKUPS = [
  { name: 'vault-2026-12-23-0941.svbak', time: '2026-12-23 09:41', size: '410 KB', reason: '保存前滚动备份', ok: true },
  { name: 'vault-2026-12-22-1830.svbak', time: '2026-12-22 18:30', size: '408 KB', reason: '删除环境前快照', ok: true },
  { name: 'vault-2026-12-20-1102.svbak', time: '2026-12-20 11:02', size: '402 KB', reason: '保存前滚动备份', ok: true },
  { name: 'vault-2026-12-15-0925.svbak', time: '2026-12-15 09:25', size: '398 KB', reason: '导入前快照', ok: true }
];

var IMPORT_ROWS = [
  { row: 2, name: '订单库 MySQL', env: '生产', user: 'report_bot', url: 'db-prod.orders.internal', note: '只读报表机器人', bad: '' },
  { row: 3, name: '订单库 MySQL', env: '生产', user: 'data_sync', url: 'db-prod.orders.internal', note: '数据同步', bad: '' },
  { row: 4, name: '官网后台', env: '生产', user: 'ops_admin', url: 'https://admin.stillvault.cn', note: '', bad: '' },
  { row: 5, name: '官网后台', env: '预发', user: 'qa_admin', url: 'https://staging.stillvault.cn', note: '验收用', bad: '' },
  { row: 6, name: '跳板机 10.0.8.21', env: '生产', user: 'audit', url: '10.0.8.21', note: '审计临时账号', bad: '' },
  { row: 7, name: '', env: '生产', user: 'unknown_user', url: '10.0.8.22', note: '', bad: '系统名为空' },
  { row: 8, name: 'NAS 文件库', env: '', user: 'media', url: 'smb://192.168.1.20', note: '', bad: '环境为空' },
  { row: 9, name: '对象存储控制台', env: '生产', user: 'legacy_archive', url: 'https://console.oss.internal', note: '历史归档', bad: '' },
  { row: 10, name: '对象存储控制台', env: '生产', user: 'dup_backup', url: 'https://console.oss.internal', note: '与已有账号重复', bad: '用户名重复（将按策略处理）' }
];

var REVIEW_PAGES = [
  { id: 'P-01', name: '初始化向导', route: '/init', states: [
    ['步骤 1 · 库位置', '/init'],
    ['步骤 2 · 弱主密码', '/init?step=2&state=weak'],
    ['步骤 2 · 两次不一致', '/init?step=2&state=mismatch'],
    ['步骤 3 · 未勾选风险确认', '/init?step=3&state=unchecked'],
    ['步骤 4 · 创建中', '/init?step=4&state=creating'],
    ['步骤 1 · 路径不可写', '/init?step=1&state=pathfail']
  ]},
  { id: 'P-02', name: '解锁页', route: '/unlock', states: [
    ['初始', '/unlock'],
    ['输入中', '/unlock?state=typing'],
    ['密码错误', '/unlock?state=error'],
    ['连续错误等待', '/unlock?state=throttle'],
    ['库文件缺失', '/unlock?state=missing'],
    ['库文件被占用', '/unlock?state=busy']
  ]},
  { id: 'P-03', name: '主工作区', route: '/vault', states: [
    ['完整数据 + 选中账号', '/vault'],
    ['空库', '/vault?state=empty'],
    ['仅有系统（无环境）', '/vault?state=systems'],
    ['窄窗口 960×640', '/vault?state=narrow']
  ]},
  { id: 'P-04', name: '系统表单', route: '/system/new', states: [
    ['新建系统', '/system/new'],
    ['编辑系统', '/system/edit'],
    ['必填错误', '/system/new?state=error'],
    ['删除系统（输入名称）', '/system/delete']
  ]},
  { id: 'P-05', name: '环境表单', route: '/env/new', states: [
    ['新建环境', '/env/new'],
    ['编辑环境', '/env/edit'],
    ['重名错误', '/env/new?state=dup'],
    ['删除环境', '/env/delete']
  ]},
  { id: 'P-06', name: '账号表单', route: '/account/new', states: [
    ['新建账号', '/account/new'],
    ['编辑账号', '/account/edit'],
    ['必填错误', '/account/new?state=error'],
    ['超长输入', '/account/new?state=long'],
    ['删除账号', '/account/delete']
  ]},
  { id: 'P-07', name: '密码生成器', route: '/vault?gen=1', states: [
    ['默认参数', '/vault?gen=1'],
    ['调整参数 + 强度反馈', '/vault?gen=1&state=adjusted'],
    ['从账号表单打开', '/account/new?gen=1']
  ]},
  { id: 'P-08', name: '全局搜索', route: '/search', states: [
    ['空输入', '/search'],
    ['有结果分组', '/search?q=orders'],
    ['无结果', '/search?q=zzzz'],
    ['备注命中', '/search?q=白名单']
  ]},
  { id: 'P-09', name: '设置', route: '/settings', states: [
    ['默认值', '/settings'],
    ['安全与锁定', '/settings?tab=lock'],
    ['有未保存更改', '/settings?tab=lock&state=dirty'],
    ['修改主密码入口', '/settings?tab=security']
  ]},
  { id: 'P-10', name: '备份与恢复', route: '/backup', states: [
    ['导出加密备份', '/backup'],
    ['导出成功', '/backup?state=exported'],
    ['导出失败', '/backup?state=exportfail'],
    ['恢复预览（覆盖/合并）', '/backup?tab=restore&state=preview'],
    ['恢复失败回滚', '/backup?tab=restore&state=failed']
  ]},
  { id: 'P-11', name: 'CSV 导入向导', route: '/import', states: [
    ['选择文件', '/import'],
    ['列映射', '/import?step=2'],
    ['预览前 20 行 + 错误行', '/import?step=3'],
    ['重复策略', '/import?step=4'],
    ['导入中', '/import?step=5'],
    ['完成汇总', '/import?step=6']
  ]},
  { id: 'P-12', name: '关于与安全说明', route: '/about', states: [
    ['版本与离线声明', '/about']
  ]},
  { id: 'P-13', name: '修改主密码', route: '/password', states: [
    ['旧密码错误', '/password?state=wrong'],
    ['强度不足', '/password?state=weak'],
    ['重加密进度', '/password?state=progress'],
    ['失败回滚', '/password?state=fail']
  ]},
  { id: 'P-14', name: '异常恢复', route: '/recovery', states: [
    ['库损坏 + 备份列表', '/recovery'],
    ['恢复中', '/recovery?state=restoring'],
    ['恢复失败', '/recovery?state=failed']
  ]},
  { id: 'P-15', name: '锁定遮罩', route: '/lock', states: [
    ['手动锁定', '/lock?reason=manual'],
    ['空闲自动锁定', '/lock?reason=idle'],
    ['系统锁屏', '/lock?reason=screen']
  ]}
];
