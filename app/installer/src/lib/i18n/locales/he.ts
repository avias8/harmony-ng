import type { InstallerCatalog } from './en';

const he: InstallerCatalog = {
  start: {
    repair: 'A Hub that no longer starts',
    repair_hint:
      'A Hub with USB recovery (U-Boot-NG): write its system again, over USB or, for a Hub Pro 2400, over the network.',
    title: 'מה ברצונך להתקין?',
    intro:
      'Harmony-NG מחליף את התוכנה של Logitech Harmony Hub ושל שלטי המסך שלו. הקבצים המקוריים נשמרים ונבדקים לפני התקנת Harmony-NG.',
    need_link: 'כבל נתונים USB, או Hub באותה רשת כמו מחשב זה',
    need_wifi: 'השם והסיסמה של רשת Wi-Fi ה-Hub צריכים להצטרף',
    need_power: 'ה-Hub מחובר לחשמל עבור כל ההתקנה',
    python: 'Python {version} במחשב הזה',
    script: 'מתקין: {path}',
    script_missing:
      'install_hub.py לא נמצא ליד אפליקציה זו. בחר אותו בתיקיית הכלים של מהדורת Harmony-NG.',
    choose_script: 'בחר install_hub.py',
    picked: 'קובץ זה פועל כתוכנית במחשב זה: בחר אותו רק מתוך מהדורת Harmony-NG.',
    python_missing:
      'יש צורך ב-Python 3.13 ומעלה ולא נמצא. התקן אותו מ-python.org, ואז פתח את האפליקציה הזו שוב.',
    python_too_old:
      'Python {version} ישן מדי. התקן את Python 3.13 ומעלה מ-python.org, ואז פתח את האפליקציה הזו שוב.',
    begin: 'התחל',
    fresh: 'Hub יד שנייה: התחל ללא מכשירים או תרחישים',
    fresh_hint:
      'משאיר את הגדרת Logitech של הבעלים הקודם מחוץ ל-Harmony-NG. בחר אותו לפני ההתקנה הראשונה: לא ניתן לבטל אותו מאפליקציה זו.',
    uboot_ng: 'Also install USB recovery (U-Boot-NG)',
    uboot_ng_hint:
      'Adds a boot loader that lets a Hub that no longer starts be repaired over USB, with no serial cable. Harmony Hub only, not the Pro 2400. Optional: the Hub runs the same without it. With it, the Pair button held at power-on starts USB recovery instead of the factory reset.',
    stopped: 'ההתקנה הופסקה.',
    network: 'רכזות ברשת שלך',
    searching: 'מחפש רכזות ברשת שלך...',
    none_found: 'אין תשובה ל-Hub ברשת שלך.',
    search_again: 'חפש שוב',
    address: 'ה-Hub לא ברשימה? כתובת ה-IP שלו',
    address_hint: 'עבור Hub ברשת או VLAN אחר שהחיפוש אינו מגיע אליו.',
    address_use: 'השתמש בכתובת זו',
    address_invalid: 'הזן כתובת IP כגון 192.168.1.20 או שם מארח.',
    hub_ng: 'Harmony-NG · {address}',
    hub_ng_version: 'Harmony-NG {version} · {address}',
    hub_stock: 'קושחה מקורית · {address}',
    hub_stock_version: 'קושחה מקורית {version} · {address}',
    update: 'עדכן דרך הרשת',
    update_hub: 'עדכן את {name} דרך הרשת',
    install: 'התקן',
    install_hub: 'התקן את Harmony-NG על {name}',
    usb: 'A Hub על USB',
    remote: 'שלט',
    remote_hint:
      'A Harmony Elite, 950, Pro 2400, Ultimate, Ultimate Home או Touch, גם עבור Hub שהותקן לפני',

    usb_stick: 'הכן דיסק-און-קי לאתחול',
    usb_stick_hint:
      'פרמט דיסק-און-קי נשלף המחובר למחשב זה (ext4, עם קבצי Harmony-NG, הגדרות ודרייברים) כך שה-Hub יוכל לאתחל ממנו בחיבור דרך רכזת USB ממונעת או כבל OTG Y.',
  },
  steps: {
    label: 'התקנת שלבים',
    detect: 'מצא את ה-Hub',
    wifi: 'Wi-Fi',
    root: 'פתח את ה-Hub',
    backup: 'גבה את הקושחה המקורית',
    deploy: 'התקן את Harmony-NG',
    kernel6: 'מערכת לינוקס 6.18',
    verify: 'בדוק את ה-Hub',

    usb_stick: 'דיסק-און-קי לאתחול',
  },
  steps_remote: {
    detect: 'מצא את השלט',
    root: 'פתח את השלט',
    backup: 'גבה את הקבצים המקוריים',
    kernel6: 'מערכת לינוקס 6.18',
    deploy: 'התקן את הממשק המרוחק',
    verify: 'בדוק את השלט',
    network: 'רשת USB',
  },
  status: {
    waiting: 'מחכה',
    running: 'בתהליך',
    percent: '{percent}%',
    done: 'בוצע',
    skipped: 'דילג',
    failed: 'נכשל',
  },
  progress: {
    amount: '{done} מתוך {total}',
    stalled: 'אין נתונים במשך {time}',
    left: 'נותרו כ-{time}',
    left_soon: 'נותרה פחות מדקה',
    waited: '{elapsed} מתוך לכל היותר {limit}',
  },
  run: {
    title_recovery: 'Repairing the Hub',
    title: 'התקנת Harmony-NG',
    writing: 'ה-Hub נכתב: השאר אותו מחובר לחשמל.',
    stopping: 'עוצרים. לשלב הריצה ניתן עד דקה להתנקות; כתיבת מערכת Linux 6.18 לעולם אינה קצרה.',
    stopping_quit:
      'מפסיק, ואז האפליקציה נסגרת. לשלב הריצה ניתן עד דקה להתנקות; כתיבת מערכת Linux 6.18 לעולם אינה קצרה.',
    stopping_kill:
      'עוצרים. ב-Windows שלב הריצה מסתיים בבת אחת, ללא ניקוי; כתיבת מערכת Linux 6.18 לעולם אינה קצרה.',
    stopping_quit_kill:
      'מפסיק, ואז האפליקציה נסגרת. ב-Windows שלב הריצה מסתיים בבת אחת, ללא ניקוי; כתיבת מערכת Linux 6.18 לעולם אינה קצרה.',
    writing_remote: 'השלט נכתב: שמור אותו על כבל ה-USB שלו.',
    uncut: 'מערכת Linux 6.18 נכתבת כעת: השאר את ה-Hub מחובר לחשמל. שלב זה אינו נקטע לעולם.',
    uncut_remote:
      'מערכת Linux 6.18 נכתבת כעת: השאר את השלט מחובר בכבל USB. שלב זה אינו נקטע לעולם.',
    stopping_uncut: 'עוצר מיד לאחר כתיבת מערכת Linux 6.18: השאר את המכשיר מחובר עד אז.',
    slow_link:
      'חיבור ה-USB איטי ({rate} KB/s): גיבוי עלול להימשך שעה. חבר את הכבל ליציאה של המחשב עצמו, לא למפצל, לתחנת עגינה או למסך, או נסה כבל נתונים אחר.',
  },
  prompt: {
    submit: 'המשך',
    yes: 'כן',
    no: 'לא',
    choose: 'בחר אפשרות.',
  },
  stop: {
    title: 'לעצור את ההתקנה?',
    message:
      'ה-Hub נכתב. עצירה עכשיו יכולה להשאיר אותו חצי מותקן: התחל שוב כדי לסיים. הגיבוי של הקושחה המקורית נשמר.',
    message_kill:
      'ה-Hub נכתב. ב-Windows, עצירה מסיימת את שלב הריצה בבת אחת, מבלי לנקות: ניתן להשאיר את ה-Hub מותקן למחצה, כאשר Harmony-NG אינו פועל, עד שתתחיל מחדש. כתיבת מערכת Linux 6.18 לעולם אינה קצרה. הגיבוי של הקושחה המקורית נשמר.',
    confirm: 'עצור',
    keep: 'המשך להתקין',
    message_remote:
      'השלט נכתב. עצירה עכשיו יכולה להשאיר אותו חצי מותקן: התחל שוב כדי לסיים. הגיבוי של הקבצים המקוריים שלו נשמר.',
    message_kill_remote:
      'השלט נכתב. ב-Windows, עצירה מסיימת את שלב הריצה בבת אחת, מבלי לנקות: ניתן להשאיר את השלט מותקן למחצה עד שתתחיל מחדש. כתיבת מערכת Linux 6.18 לעולם אינה קצרה. הגיבוי של הקבצים המקוריים שלו נשמר.',
    message_uncut:
      'מערכת Linux 6.18 נכתבת כעת. קטיעה עלולה למנוע מה-Hub לעלות, לכן ההתקנה תיעצר רק בסיום שלב זה בעוד דקות ספורות. השאר את ה-Hub מחובר עד אז.',
    message_uncut_remote:
      'מערכת Linux 6.18 נכתבת כעת. קטיעה עלולה למנוע מהשלט לעלות, לכן ההתקנה תיעצר רק בסיום שלב זה בעוד דקות ספורות. השאר את השלט מחובר בכבל USB עד אז.',
    confirm_uncut: 'עצור לאחר שלב זה',
  },
  done: {
    recovery_title: 'The Hub is repaired',
    recovery_hint:
      'The Hub runs the Linux 6.18 system of this release, with its settings. A Hub whose install or rollback was cut short needs that tool run again. Its web UI can take a minute to answer.',
    recovery_remote_title: 'The remote is repaired',
    recovery_remote_hint: 'The remote runs Harmony-NG again, with its settings.',
    title: 'Harmony-NG הותקן',
    address: 'כתובת Hub',
    open_web_ui: 'פתח את ממשק המשתמש של האינטרנט',
    backup: 'גיבוי של הקושחה המקורית',
    backup_hint: 'שמור את זה: זה מחזיר את הקושחה המקורית ל-Hub.',
    remote_hint: 'Harmony-NG פועל גם בשלטי מסך Harmony: התקן אחד כעת, או מאוחר יותר ממסך ההתחלה.',
    remote_title: 'שלט מוכן',
    remote_backup: 'גיבוי של הקבצים המקוריים של השלט',
    remote_backup_hint: 'שמור את זה: זה מחזיר את הקבצים המקוריים לשלט.',
    another: 'שלט נוסף',
    another_hint: 'שלט נוסף: נתק את זה, חבר את הבא, ואז התקן אותו.',
    remote_ui: 'ממשק מרוחק (remote_ui)',
    paired: 'בשילוב עם Hub',
    unpaired: 'עדיין לא משויך ל-Hub',
    unpaired_hint:
      'בשלט, פתח את הגדרות > מערכת > התאמה וקישור RF > התחל צימוד ל-Hub, ולאחר מכן לחץ על התאמה באפליקציית האינטרנט של ה-Hub (הגדרות > שלטים) תוך 30 שניות.',
    finish: 'סיים',
    no_rollback: 'הגיבוי דולג: בלעדיו אין דרך לחזור לקושחה של Logitech ב-Hub הזה.',
    no_rollback_remote: 'גיבוי דולג: בלעדיו אין דרך לחזור לקושחה המקורית של השלט הזה.',

    reconnect_network: 'חבר מחדש את הרשת שלך (Wi-Fi, Ethernet או VPN) כעת.',
    usb_stick_ready:
      'הדיסק-און-קי מוכן לאתחול. נתק את ה-Hub ואת הדיסק-און-קי ממחשב זה, חבר אותם יחד עם רכזת USB ממונעת או כבל OTG Y (לפחות 2A), והפעל כדי לאתחל מ-USB.',
  },
  remote: {
    open: 'התקן שלט',
    title: 'חבר את השלט',
    intro:
      'עבור Harmony Elite, 950, Pro 2400, Ultimate, Ultimate Home ו-Touch. ברגע שהוא מחובר לחשמל, ההתקנה מפעילה את שלביה בזה אחר זה בחלון זה.',
    before: 'לפני שמתחילים',
    unplug_hub: 'נתק את כבל ה-USB של ה-Hub מהמחשב הזה',
    plug_remote: 'חבר את השלט באמצעות כבל נתונים USB, ביציאה התחתונה שלו (לא עריסת הטעינה)',
    steps: 'שלבים',
    root_hint:
      'שלט עם הקושחה המקורית שלו, פעם אחת: נותן למחשב זה גישה אליו ושומר את הקבצים המקוריים שלו.',
    kernel6_hint:
      'המערכת שעליה פועל ממשק Harmony-NG: כ-20 דקות בפעם הראשונה, עם הגיבוי; מתעדכן בכל מהדורה חדשה.',
    deploy_hint: 'הממשק של השלט, מתעדכן בכל מהדורה חדשה.',
    next_remote:
      'שלט נוסף: נתק את זה, חבר את הבא והתחל מחדש. עם כל מהדורה חדשה של Harmony-NG, התקן כל שלט מחדש: מדלגים על השלבים שכבר יש לו.',
    no_answer:
      'ייתכן ששלט שהוגדר עם מהדורה ישנה יותר לא יענה לאחר חיבורו: הפעל אותו מחדש עם כבל USB מחובר, ואז התחל מחדש.',
    guide: 'מדריך מרחוק',
    start: 'התקן בשלט הזה',
    stopped: 'התקנת השלט הופסקה.',
    plug_direct: 'ליציאה של המחשב עצמו: מפצל, תחנת עגינה או מסך עלולים להאט מאוד את הגיבוי',
    uboot_ng_hint:
      'מומלץ. טוען אתחול המאפשר לתקן שלט שאינו מופעל עוד באמצעות USB. עדכוני מערכת דרך ה-Hub דורשים אותו. הוא גם מפנה מקום נוסף לנתונים. בפעם הראשונה התהליך ארוך יותר והשלט מופעל מחדש כמה פעמים: השאר אותו מחובר לכבל ה-USB.',
  },
  recovery: {
    open: 'Repair',
    title: 'Repair a Hub in USB recovery',
    intro:
      'For a Hub with USB recovery (U-Boot-NG) that no longer starts. The Linux 6.18 system of this release is written again; its settings, devices and activities stay.',
    before: 'Before you start',
    enter:
      'Unplug the Hub. Hold Pair while you plug it into this computer with a USB data cable, until its light turns amber.',
    auto: 'A Hub that keeps restarting by itself enters USB recovery on its own after seven tries: its light is amber. A Hub that hangs or was unplugged does not: use Pair.',
    pro: 'A Hub Pro 2400 is repaired over the network: connect it to this network with Ethernet.',
    address: 'כתובת IP של הרכזת במצב שחזור (אופציונלי)',
    address_hint:
      'השאר ריק כדי לחפש ב-USB וברשת זו. הנתב שלך מציג את הכתובת: Hub Pro 2400 שומר על הכתובת הרגילה שלו, אלא אם הוגדרה כתובת קבועה ברכזת.',
    remote:
      'A screen remote with USB recovery is repaired over USB: connect it to this computer and hold OK and Mute while it starts, until its screen shows the fastboot band. A remote whose system does not start shows it by itself.',
    steps: 'Steps',
    kernel6_hint: 'The kernel and the root file system of this release.',
    verify_hint: 'The Hub starts its system again.',
    start: 'Repair this Hub',
    stopped: 'The repair was stopped.',
  },
  failed: {
    title: 'ההתקנה נעצרה',
    step: 'בשלב {step}',
    retry_hint: 'נסה שוב מפעיל את ההתקנה שוב.',
    invalid_line: 'המתקין שלח שורה שהאפליקציה הזו לא יכולה לקרוא.',
    unsupported_version:
      'מתקין זה חדש יותר מהאפליקציה הזו. השתמש באפליקציה מאותה מהדורה של Harmony-NG.',
    no_result: 'המתקין נעצר מבלי לומר כיצד הסתיימה ההתקנה.',
  },
  backup: {
    skip: 'דלג על הגיבוי',
    skip_hint_hub:
      'רק ל-Hub שאת הקושחה המקורית שלו כבר שמרת. המתקין שואל לפני שהוא ממשיך בלי גיבוי.',
    skip_hint_remote:
      'המתקין כבר משתמש בגיבוי מלא של מערכת השלט אם הוא מוצא אחד במחשב הזה. בלי גיבוי, הוא שואל לפני שהוא ממשיך.',
  },
  diagnose: {
    help: 'משהו לא עובד?',
    hint: 'בדוק את הדרך אל ה-Hub ואל השלט, בלי להתקין דבר',
    open: 'אבחון',
    title: 'אבחון',
    intro: 'בודק את המחשב הזה ואת ה-Hub והשלט שהוא מגיע אליהם. שום דבר לא מותקן או משתנה בהם.',
    computer: 'המחשב הזה',
    hub: 'Hub',
    remote: 'שלט',
    status_ok: 'תקין',
    status_warn: 'כדאי לבדוק',
    status_fail: 'בעיה',
    running: 'בודק... בחיבור איטי זה עלול להימשך דקה.',
    again: 'בדוק שוב',
    export: 'ייצא דוח',
    file: 'harmony-ng-diagnostics.log',
    saved: 'הדוח נשמר ב-{path}',
    report_hint:
      'הדוח מכיל את התוצאות האלה ואת יומן ניפוי הבאגים, עם היומן של ההתקנה האחרונה. אין בו סיסמה, אבל יש בו שמות של ה-Hubs שלך וכתובות הרשת שלהם: קרא אותו לפני שאתה מצרף אותו לדיווח ציבורי.',
  },
  hub: {
    address: 'כתובת Hub להרצה הבאה: {address}',
    resume: 'אם ה-Hub עונה בכתובת זו, השלבים שכבר יש לו מדלגים.',
    forget: 'תשכח מהכתובת הזו',
  },
  log: {
    title: 'יומן ניפוי באגים',
    filter: 'הצג',
    filter_debug: 'ניפוי באגים',
    filter_info: 'מידע',
    filter_warn: 'אזהרות',
    filter_error: 'שגיאות',
    level_debug: 'ניפוי באגים',
    level_info: 'מידע',
    level_warn: 'אזהרה',
    level_error: 'שגיאה',
    copy: 'העתק',
    copied: 'השורות הועתקו',
    copy_failed: 'לא ניתן היה להעתיק את השורות.',
    export: 'יומן ייצוא',
    file: 'harmony-ng-install.log',
    saved: 'היומן נשמר ב-{path}',
    save_failed: 'לא ניתן היה לשמור את היומן: {error}',
    empty: 'עדיין אין שורות.',
    shown: 'ערכים המוצגים: {shown} או {total}',
  },
  errors: {
    python_missing: 'Python 3.13 ואילך לא נמצא.',
    python_too_old: 'Python {version} ישן מדי: המתקין צריך גרסה 3.13 ומעלה.',
    script_missing: '{path} לא נמצא.',
    busy: 'התקנה כבר פועלת.',
    spawn: 'תוכנית ההתקנה לא הצליחה להפעיל: {detail}',
    unknown: 'משהו השתבש: {detail}',
  },
  script: {
    check: {
      system: '{system}',
      ssh_client: '{version}',
      no_ssh_client: 'לקוח OpenSSH לא נמצא ({missing})',
      ssh_key: 'מפתח SSH {name}',
      no_ssh_key: 'אין במחשב הזה מפתח SSH של Harmony-NG: ההתקנה הראשונה יוצרת אחד',
      hub_no_usb: 'אין Hub ב-USB',
      hub_usb: 'Hub ב-USB',
      hub_usb_ng: 'Hub ב-USB, עם Harmony-NG',
      hubs: 'ברשת: {names}',
      no_hubs: 'שום Hub לא ענה ברשת',
      remote_no_usb: 'אין שלט ב-USB',
      remote_hid: 'שלט ב-USB, קושחה מקורית {version}',
      remote_driver: 'שלט ב-USB, אבל אין במחשב הזה מנהל התקן לרשת ה-USB שלו',
      remote_usb: 'שלט ב-USB, ברשת ה-USB שלו',
      remote_address: 'למתאם רשת ה-USB יש רק את הכתובת {ip}, שאינה מגיעה אל השלט',
      address: 'מתאם רשת USB ב-{ip}',
      ssh_silent: '{ip} לא עונה ב-SSH (הקושחה המקורית עדיין לא נפתחה, או שהמכשיר מופעל מחדש)',
      ssh_key_changed: 'מפתח המארח של SSH ב-{ip} השתנה מאז שהמחשב הזה ראה אותו לאחרונה',
      ssh_timeout:
        'הכניסה ב-SSH ב-{ip} לא נענתה בזמן: ייתכן שהמכשיר עסוק או מופעל מחדש. בדוק שוב בעוד דקה',
      ssh_refused: 'root לא מצליח להיכנס ב-SSH ב-{ip} עם המפתח של המחשב הזה',
      ssh: 'root נכנס ב-SSH ב-{ip}',
      kernel_version: 'Harmony-NG {version}, Linux {kernel}',
      kernel: 'Linux {kernel}',
      space: '{free} MB פנויים ב-{folder}',
      no_api: 'השירותים של Harmony-NG לא עונים ב-Hub',
      channel_update: 'ערוץ העדכונים {channel}: גרסה {version} זמינה',
      channel: 'ערוץ העדכונים {channel}: מעודכן',
      plugins_stale: 'תוספים שנבנו לפלטפורמה אחרת, ולכן לא מופעלים: {names}',
      plugins: 'תוספים שמתאימים למערכת הזו: {count}',
      no_speed: 'בדיקת המהירות לא נענתה',
      speed_slow:
        'חיבור USB איטי: {up} KB/s למעלה, {down} KB/s למטה. חבר את הכבל ליציאה של המחשב עצמו (לא למפצל, לתחנת עגינה או למסך), או נסה כבל נתונים אחר',
      speed: 'חיבור: {up} KB/s למעלה, {down} KB/s למטה',

      network_conflict_hub: 'הרשת {interfaces} חופפת לרשת ה-USB של ה-Hub (192.168.7.x)',
      network_conflict_remote: 'הרשת {interfaces} חופפת לרשת ה-USB של השלט (192.168.2.x)',
    },
    detect: {
      recovery_searching: 'Looking for a Hub in USB recovery, on USB and on the network',
      recovery_usb: 'Found a Hub in USB recovery on USB ({version})',
      recovery_udp: 'Found a Hub Pro 2400 in recovery at {address} ({version})',
      recovery_remote: 'Found a remote in USB recovery on USB ({version})',
      looking: 'מחפש את ה-Hub',
      ssh_system: 'ה-Hub ב-{ip} עונה על SSH (מערכת לינוקס 6.18)',
      ssh_ng3: 'ה-Hub ב-{ip} עונה על SSH (הגרעין המקורי, Harmony-NG 3.x)',
      ssh_rooted: 'ה-Hub ב-{ip} עונה על SSH (קושחה מקורית, כבר פתוחה)',
      lan: 'Hub ברשת ב-{ip} (עדיין לא פתוח)',
      usb: 'Hub על USB',
      usb_ng: 'Hub על USB עם Harmony-NG; root עדיין לא נכנס דרך SSH ב-{ip}',
      searching: 'מחפש רכזות ברשת',
      remote_looking: 'מחפש את השלט ב-USB',
      remote_ssh_stock: 'השלט עונה על SSH (הליבה המקורית, כבר פתוחה)',
      remote_ssh_system: 'השלט עונה על SSH (מערכת לינוקס 6.18)',
      remote_hid: '{model} על USB, קושחה מקורית {version}',
      remote_http: 'שלט ברשת ה-USB שלו עם הקושחה המקורית (עדיין לא פתוחה)',
      remote_network: 'שלט ב-USB; רשת ה-USB שלה עדיין לא עונה',

      waiting_disconnect: 'ממתין לניתוק {interfaces}',
      waiting_reconnect: 'ממתין לחיבור מחדש של הרשת',
      remote_waiting_disconnect: 'ממתין לניתוק {interfaces}',
    },
    network: {
      remote_after_root: 'רשת ה-USB של השלט עולה ברגע שהיא נפתחת',
      remote_up: 'השלט עונה ב-{ip}',
      remote_waiting: 'ממתין לרשת USB של השלט',
      remote_driver: 'Windows זקוק למנהל התקן הרשת USB של השלט',
      remote_address: 'מקצה כתובת למתאם הרשת USB של השלט (Windows מבקשת הרשאות מנהל)',
    },
    wifi: {
      rooted: 'ה-Hub כבר פתוח',
      on_network: 'ה-Hub כבר נמצא ברשת',
      harmony_ng: 'Harmony-NG כבר פועל על ה-Hub',
      settings: 'הגדרות Wi-Fi',
      kept: 'ה-Hub שומר על ה-Wi-Fi שלו (השלב הבא בודק שהוא מחובר)',
      set: 'השלב הבא שולח את ההגדרות עבור "{ssid}" על פני USB',
    },
    root: {
      ssh_works: 'גישת שורש מעל SSH כבר עובדת',
      rooting: 'פתיחת ה-Hub (גישה ל-SSH, גיבוי של הקושחה המקורית)',
      usb_key: 'התקנת מפתח SSH על פני USB',
      done: 'גישת שורש דרך SSH עובדת ב-{ip}',
      remote_rooting: 'פתיחת השלט (גישה SSH, גיבוי של הקבצים המקוריים שלו)',
    },
    backup: {
      ng3: 'ה-Hub כבר לא מריץ את הקושחה המקורית: Harmony-NG מותקן',
      system: 'ה-Hub כבר לא מריץ את הקושחה המקורית: הוא מריץ את מערכת Linux 6.18',
      earlier: 'צולם לפני: {path}',
      saving: 'גיבוי /cache ו-/data',
      saved: 'נשמר ונבדק: {path}',
      remote_system: 'השלט כבר מריץ את מערכת Linux 6.18',
      remote_saving: 'גיבוי של /data, /opt/luadraws ו-/etc של השלט',
      skipped_none: 'דילוג: אין במחשב הזה גיבוי לחזור אליו',
    },
    kernel6: {
      recovery_writing: 'Writing the Linux 6.18 system of this release',
      recovery_kernel: 'Writing the kernel',
      recovery_root: 'Writing the root file system',
      recovery_linux: 'Writing the kernel of the remote',
      recovery_remote_done: 'The kernel of the remote is written',
      recovery_done: 'The kernel and the root file system are written',
      kept: 'ה-Hub שומר על מערכת Linux 6.18 שלו',
      moved: 'ה-Hub מריץ את מערכת Linux 6.18 (עבר מ-{old} ל-{new})',
      switching: 'מעבר למערכת Linux 6.18',
      updating: 'עדכון מערכת Linux 6.18',
      unchanged: 'ל-Hub כבר יש את הליבה ואת מערכת הקבצים הבסיסית הזו',
      done: 'ה-Hub מריץ את מערכת לינוקס 6.18',
      uboot_ng: 'The Hub runs the Linux 6.18 system, with USB recovery (U-Boot-NG)',
      uboot_ng_refused:
        'The Hub runs the Linux 6.18 system; USB recovery (U-Boot-NG) was not installed, nothing was written',
      remote_kept: 'השלט שומר על מערכת Linux 6.18 שלו',
      remote_preparing: 'התקנה של מה שהמתג צריך על הקרנל המקורי',
      remote_done: 'השלט מריץ את מערכת Linux 6.18',
      remote_unchanged: 'השלט כבר כולל את הליבה ומערכת הקבצים הזו',
      remote_uboot_ng: 'השלט מריץ את מערכת Linux 6.18, עם שחזור USB (U-Boot-NG)',
      remote_uboot_ng_refused: 'השלט מריץ את מערכת Linux 6.18; שחזור USB (U-Boot-NG) לא הותקן',
      remote_uboot_ng_installing: 'מתקין שחזור USB (U-Boot-NG): השאר את השלט מחובר לכבל',
    },
    deploy: {
      deploying: 'התקנת Harmony-NG',
      done: 'Harmony-NG מותקן',
    },
    verify: {
      recovery_starting: 'Starting the Hub',
      recovery_done: 'The Hub started its system',
      recovery_remote_starting: 'Starting the remote',
      recovery_remote_done: 'The remote started its system',
      checking: 'בדיקת השירותים וממשק המשתמש באינטרנט',
      moved: 'ה-Hub עבר מ-{old} ל-{new} לאחר הפריסה',
      done: 'השירותים פועלים וממשק המשתמש של האינטרנט עונה',
      plugins: 'מעדכן תוספים עבור מערכת זו: {count}',
      done_plugins: 'השירותים פועלים וממשק האינטרנט מגיב. עדכן תוספים אלה בהגדרות, תוספים: {names}',
      done_plugins_unchecked:
        'השירותים פועלים וממשק האינטרנט מגיב. לא ניתן היה לבדוק תוספים: בדוק בהגדרות, תוספים.',
      remote_checking: 'בודקים שהממשק של השלט פועל',
      remote_paired: 'ממשק השלט {version} פועל; השלט משויך ל-Hub',
      remote_unpaired: 'ממשק השלט {version} פועל; השלט עדיין לא משויך ל-Hub',
    },
    prompt: {
      host_key:
        'מפתח המארח SSH של {ip} השתנה (Hub נפתח שוב, אופס או הוחלף?). לשכוח את המפתח הישן ולסמוך על החדש?',
      hub_ip: 'כתובת ה-IP של ה-Hub ברשת שלך',
      method: 'איך ה-Hub מחובר?',
      method_usb: 'כבל USB (Harmony Hub)',
      method_lan: 'רשת בלבד (Harmony Pro 2400, או Hub ש-USB לא רואה)',
      wifi_setup: 'האם להגדיר את ה-Wi-Fi של ה-Hub עכשיו? (לא: זה כבר נמצא ברשת 2.4 גיגה-הרץ שלך)',
      wifi_ssid: 'שם רשת Wi-Fi (2.4 GHz)',
      wifi_ssid_empty: 'שם הרשת לא יכול להיות ריק. שם רשת Wi-Fi (2.4 GHz)',
      wifi_password: 'סיסמת Wi-Fi עבור "{ssid}"',
      root_wifi_ssid: 'שם רשת Wi-Fi (2.4 GHz)',
      root_wifi_password: 'סיסמת Wi-Fi עבור "{ssid}"',
      battery:
        'האם ה-Hub מופעל ממקור מגובה סוללה (בנק כוח, מחשב נייד)? הפסקת חשמל בזמן שהגרעין נכתב יכול לעצב אותו.',
      battery_stock:
        'האם ה-Hub מופעל ממקור מגובה בסוללה (בנק כוח, מחשב נייד)? הפסקת חשמל בזמן שהגרעין נכתב יכול לעצב אותו. הכל ב-/cache הולך (מערכת Linux 6.18 מייצרת מערכת חדשה; לאחר מכן ההתקנה מחזירה את הקבצים של Harmony-NG).',
      battery_old_layout:
        'האם ה-Hub מופעל ממקור מגובה בסוללה (בנק כוח, מחשב נייד)? הפסקת חשמל בזמן שהגרעין נכתב יכול לעצב אותו. הכל ב-/cache מלבד דגלי האתחול הולך (ההתקנה מחזירה את הקבצים של Harmony-NG).',
      firmware_update:
        'הקושחה אינה העדכנית ביותר. להוריד ולהתקין תחילה את הקושחה הרשמית העדכנית ביותר ({version})?',
      icons:
        'הגדרות ה-Hub שלך דורשות {count} סמלים מקוריים. להוריד את קושחת השלט של Logitech כדי לחלץ ולהעביר רק את הסמלים האלה (ולא את הארכיון המלא)?',
      fallback_wifi_ssid:
        'שם רשת Wi-Fi Fallback (השאירו אותו ריק כדי לדלג עליו, עבור Ethernet בלבד)',
      fallback_wifi_password: 'סיסמת Fallback Wi-Fi (ריקה עבור רשת פתוחה)',
      fastboot_password: 'סיסמת השחזור של רכזת זו',
      fastboot_password_again: 'הסיסמה שגויה. סיסמת השחזור של רכזת זו',
      method_update: 'עדכן {name} ב-{address} דרך הרשת (Harmony-NG)',
      method_install: 'התקן ב-{name} ב-{address} (קושחה מקורית)',
      remote_driver: 'להתקין את מנהל ההתקן של הרשת USB עבור השלט כעת? Windows מבקש זכויות מנהל.',
      remote_switch:
        'השלט מופעל מחדש במערכת Linux 6.18. שמור אותו טעון ועל כבל ה-USB שלו עד שהוא חוזר (כ-20 דקות עם הגיבוי שלו). לְהַמשִׁיך?',

      icons_archive:
        '{file} לא נמצא. לבנות אותו עכשיו (בערך 1,350 אייקוני מכשירים ותרחישים, מגיבוי מרוחק במחשב זה כאשר יש כזה, אחרת מהקושחה המרוחקת של Logitech)?',
      network_conflict_hub:
        'מחשב זה מחובר ל-{interfaces}, שחופפת לרשת ה-USB של ה-Hub (192.168.7.x). כיצד ברצונך להמשיך?',
      conflict_usb: 'המשך דרך USB (נתק רשת זמנית)',
      conflict_lan: 'עבור להתקנה דרך הרשת (LAN)',
      network_reconnect_hub:
        'חבר מחדש את הרשת כעת כדי שמתקין התוכנה יוכל להגיע אל ה-Hub דרך הרשת המקומית. מוכן להמתין לחיבור מחדש של הרשת?',
      network_conflict_remote:
        'מחשב זה מחובר ל-{interfaces}, שחופפת לרשת ה-USB של השלט (192.168.2.x). נתק רשת זו זמנית לפני שתמשיך (השאר אותה מחוברת רק אם אתה עדיין זקוק לבדיקת קושחה מקוונת). מוכן לנתק ולהמתין?',
      usb_stick_none:
        'לא נמצא דיסק-און-קי נשלף במחשב זה. לחבר דיסק-און-קי ולבדוק שוב? (לא מדלג על הכנת הדיסק.)',
      usb_stick_device: 'בחר את הדיסק-און-קי למחיקה ולהכנה לאתחול Hub זה',
      usb_stick_option: '{label}',
      usb_stick_skip: 'דלג על הכנת דיסק-און-קי (השאר את ה-Hub על הפלאש)',
      usb_stick_format:
        'למחוק את כל הנתונים ב-{label} (מספר סידורי {serial}) ולהתקין עליו את מערכת האתחול של ה-Hub ‘{system}’?',
    },
    error: {
      recovery_not_found: 'No Hub in USB recovery was found within {limit} s.',
      recovery_several: '{count} Hubs in USB recovery were found.',
      recovery_images: 'The Linux 6.18 system of this release cannot be used: {detail}',
      recovery_usb_access: 'The Hub in USB recovery cannot be opened: {detail}',
      recovery_not_hub:
        'The device in fastboot mode is not a Hub in USB recovery ({version}): nothing was written.',
      recovery_device: 'The Hub in USB recovery stopped answering: {detail}',
      recovery_write: 'Writing the {part} failed: {detail}',
      recovery_no_start: 'The Hub did not start its system within {limit} s.',
      recovery_remote_no_start: 'The remote did not start its system within {limit} s.',
      host_key_changed: 'מפתח המארח SSH של {ip} השתנה.',
      unknown_kernel: '{ip} מריץ את הקרנל {release}: לא Harmony Hub.',
      no_address: 'לא ניתנה כתובת Hub.',
      root_failed: 'פתיחת ה-Hub הופסקה (סטטוס יציאה {status}); ראה את יומן ניפוי הבאגים.',
      no_ssh: 'ה-Hub נפתח, אבל ה-root לא מתחבר מעל SSH ב-{ip}.',
      no_ssh_usb_key: 'מפתח SSH הותקן מעל USB, אך שורש אינו מתחבר מעל SSH ב-{ip}.',
      usb_network:
        'ה-Hub ב-USB מריץ את Harmony-NG, אבל SSH לא עונה לא ברשת ה-USB שלה ({ip}) ולא מעל Wi-Fi.',
      ssh_key: 'אין מפתח SSH להתקנה מעל USB: {error}',
      usb_key_failed:
        'ה-Hub לא לקח מפתח SSH על פני USB (מצב יציאה {status}); ראה את יומן ניפוי הבאגים.',
      backup_failed: 'אין גיבוי מסומן של הקושחה המקורית: לא נכתב יותר ל-Hub.',
      kernel6_required: 'Harmony-NG זה זקוק למערכת Linux 6.18; ה-Hub מריץ את הליבה המקורית.',
      kernel6_failed:
        'כתיבת מערכת Linux 6.18 הופסקה (סטטוס יציאה {status}); ראה את יומן ניפוי הבאגים.',
      deploy_missing: 'deploy_hub.py לא נמצא ליד תוכנית ההתקנה.',
      deploy_failed: 'התקנת Harmony-NG הופסקה (מצב יציאה {status}); ראה את יומן ניפוי הבאגים.',
      verify_ssh: 'SSH עד {ip} נכשלו: לא ניתן היה לבדוק את השירותים.',
      verify_daemon: 'hub_daemon לא פועל ב-Hub.',
      verify_web: 'ממשק המשתמש של האינטרנט אינו עונה על {ip}:{port}.',
      internal: 'שגיאה בלתי צפויה: {error}',
      no_ssh_client: 'לקוח OpenSSH לא נמצא ({missing}).',
      known_hosts: 'לא ניתן להשתמש בקובץ ה-known_hosts של SSH: {problem}',
      cancelled: 'בוטל: לא נעשה יותר.',
      cancelled_stop: 'בוטל: {stop}.',
      interrupted: 'נקטע.',
      interrupted_stop: 'מופרע: {stop}.',
      interrupted_step: 'נקטע',
      ng_no_ssh: '{name} ב-{ip} מריץ את Harmony-NG, אבל ה-root לא מתחבר דרך SSH מהמחשב הזה.',
      remote_unknown_kernel: 'המכשיר ב-{ip} מריץ את הקרנל {release}: לא שלט הרמוני.',
      remote_tool_missing: '{tool} לא נמצא ליד המתקין.',
      remote_driver: 'לרשת USB של השלט אין דרייבר במחשב זה.',
      remote_no_ssh: 'השלט עונה ב-SSH, אבל ה-root לא מתחבר עם המפתח של המחשב הזה.',
      remote_address: 'למתאם הרשת USB של השלט אין כתובת ברשת של השלט.',
      remote_ssh_silent: 'השלט זמין בכתובת {ip}, אך שירות SSH שלו אינו מגיב.',
      remote_no_answer: 'רשת ה-USB של השלט נמצאת שם, אך השלט אינו עונה ב-{ip}.',
      remote_usb_access: '{details}',
      remote_none: 'לא נמצא שלט ב-USB.',
      remote_root_failed: 'פתיחת השלט נעצרה (מצב יציאה {status}); ראה את יומן ניפוי הבאגים.',
      remote_no_ssh_after_root: 'השלט נפתח, אבל ה-root לא מתחבר דרך SSH ב-{ip}.',
      remote_backup_failed: 'אין גיבוי מסומן של השלט: לא נכתב לו יותר.',
      remote_kernel6_required: 'Harmony-NG זה זקוק למערכת Linux 6.18; השלט מריץ את הליבה המקורית.',
      remote_deploy_failed:
        'התקנת Harmony-NG על השלט הופסקה (מצב יציאה {status}); ראה את יומן ניפוי הבאגים.',
      remote_kernel6_failed:
        'כתיבת מערכת Linux 6.18 לשלט הופסקה (סטטוס יציאה {status}); ראה את יומן ניפוי הבאגים.',
      remote_verify_ssh: 'SSH לשלט נכשל: לא ניתן היה לבדוק את הממשק שלו.',
      remote_verify_ui: 'הממשק של השלט (remote_ui) אינו פועל.',
      remote_verify_version: 'הממשק של השלט אינו זה של המהדורה הזו.',
      remote_hub_on_usb: 'Harmony Hub נמצא ב-USB, לא בשלט.',

      network_conflict: 'הרשת המתנגשת ({interfaces}) עדיין פעילה, ולכן התקן ה-USB לא נוסה שוב.',
      network_reconnect: 'לא זוהה חיבור רשת מקומי לפני המעבר להתקנה דרך הרשת.',
      remote_network_conflict: 'הרשת המתנגשת ({interfaces}) עדיין פעילה, ולכן השלט לא נוסה שוב.',
      usb_stick_name: 'שם מערכת דיסק-און-קי לא תקין: {name}.',
      usb_stick_images: 'harmony-hub-usb.uImage או harmony-hub-rootfs.sqfs חסרים בגרסה זו.',
      usb_stick_mke2fs:
        'mke2fs (e2fsprogs) לא נמצא במחשב זה, ולכן לא ניתן לפרמט את הדיסק-און-קי כ-ext4.',
      usb_stick_no_uboot: 'ל-Hub זה לא מותקן U-Boot-NG, הנדרש לאתחול מדיסק-און-קי.',
      usb_stick_missing: 'הדיסק-און-קי שנבחר אינו זמין עוד.',
      usb_stick_seed: 'לא ניתן להעתיק את נתוני ה-Hub עבור הדיסק-און-קי.',
      usb_stick_format: 'לא ניתן להכין את הדיסק-און-קי: {error}',
    },
    hint: {
      recovery_not_found:
        'Hold Pair while you plug in the Hub, until its light turns amber, then start again. A Hub Pro 2400 must be on this network over Ethernet.',
      recovery_several: 'Connect only the Hub to repair, then start again.',
      recovery_images: 'Use the installer of a complete Harmony-NG release.',
      recovery_usb_access:
        'On Linux, install the udev rule of the release (tools/udev/60-harmony.rules), plug the Hub in again, then start again.',
      recovery_not_hub: 'Unplug other devices in fastboot mode, such as a phone, and start again.',
      recovery_device:
        'Keep the Hub plugged in: it stays in USB recovery until a system is written. Start again; if its light is off, hold Pair while you plug it in.',
      recovery_write:
        'Keep the Hub plugged in and start again: it stays in USB recovery until a system is written.',
      recovery_no_start:
        'If its light is amber, it is in USB recovery again: start again, and send the exported log if it happens again.',
      recovery_no_start_net:
        'המערכת נכתבה. רכזת עם כתובת קבועה עונה בכתובת זו, לא בזו שהייתה לה בשחזור, ורכזת שה-Ethernet שלה כבוי אינה עונה ברשת: חפש אותה שם. אם הנורית שלה כתומה, היא שוב במצב שחזור: התחל מחדש.',
      recovery_remote_no_start:
        'If it shows the logo with the fastboot band, it is in USB recovery again: start again, and send the exported log if it happens again.',
      host_key_changed: 'בדוק ש-{ip} הוא ה-Hub שלך, ואז הפעל שוב את ההתקנה וקבל את המפתח החדש.',
      check_address: 'בדוק את הכתובת של ה-Hub.',
      enter_address: 'הזן את הכתובת של ה-Hub.',
      root_failed: 'תקן את הסיבה לשמות יומן ניפוי הבאגים, ולאחר מכן הפעל את ההתקנה שוב.',
      no_ssh: 'בדוק ש-{ip} היא הכתובת של ה-Hub, ואז הפעל שוב את ההתקנה.',
      usb_network:
        'נתק את הכבל USB, חבר אותו שוב והמתן דקה: מחשב זה חייב להגדיר מתאם רשת עבור Hub (כתובת 192.168.7.2). לאחר מכן הפעל שוב את ההתקנה.',
      ssh_key: 'תקן את המפתח ששמו, ואז הפעל את ההתקנה שוב.',
      usb_key_failed:
        'כאשר יומן ניפוי הבאגים אומר של-Hub כבר יש מפתח, או שה-Hub מריץ את Harmony-NG 3.x (שאינו לוקח מפתח על פני USB), העתק את המפתח איתו נפתח Hub (קבצי ה-harmony_owner_ בתיקייה .ssh של המחשב הזה, התקינו את התיקיה הזו של המחשב הזה, ולאחר מכן התקינו את התיקיה הזו של המחשב. שוב.',
      backup_failed: 'תקן את הסיבה לשמות יומן ניפוי הבאגים, ולאחר מכן הפעל את ההתקנה שוב.',
      kernel6_required: 'הפעל את ההתקנה שוב עם מערכת Linux 6.18.',
      deploy_missing: 'השתמש במתקין של חבילת מהדורה מלאה.',
      verify_ssh: 'המתן עד שה-Hub יחזור, ואז פתח את ממשק המשתמש באינטרנט בדפדפן.',
      verify_daemon: 'בדוק את /tmp/harmony-init.log ב-Hub.',
      verify_web: 'המתן דקה ופתח אותו בדפדפן; בדוק את /tmp/harmony-init.log ב-Hub.',
      kernel_write:
        'קרא את השורות האחרונות של יומן ניפוי הבאגים: כשהם אומרים שכתיבת הקרנל נכשלה, אל תפעיל מחדש את ה-Hub ותפעיל את ההתקנה שוב בבת אחת.',
      resume: 'הפעל את ההתקנה שוב: הוא בודק את ה-Hub ומדלג על השלבים שכבר בוצעו.',
      run_again: 'הפעל שוב את ההתקנה.',
      no_ssh_client:
        'התקן את לקוח OpenSSH (Windows: הגדרות > תכונות אופציונליות > לקוח OpenSSH), ואז הפעל את ההתקנה שוב.',
      known_hosts: 'תקן את הבעלים של הקובץ שהוא שם.',
      ng_no_ssh:
        'הפעל את ההתקנה במחשב שהתקין את Harmony-NG על ה-Hub הזה: יש לו את המפתח SSH של Hub. אם ה-Hub זה עתה הופעל מחדש, המתן דקה ונסה שוב.',
      remote_kernel_write:
        'קרא את השורות האחרונות של יומן ניפוי הבאגים: כשהם אומרים שכתיבת הקרנל נכשלה, אל תפעיל מחדש את השלט ותפעיל את ההתקנה שוב בבת אחת.',
      remote_resume: 'הפעל את ההתקנה שוב: הוא בודק את השלט ומדלג על השלבים שכבר בוצעו.',
      remote_driver: 'התקן את מנהל ההתקן (Windows מבקש זכויות מנהל), ולאחר מכן הפעל את ההתקנה שוב.',
      remote_driver_manual:
        'Windows לא הצליח להתקין בעצמו את מנהל ההתקן של רשת ה-USB של השלט. ב-Device Manager, לחץ לחיצה ימנית על השלט (התקן USB טורי או יציאת COM, או התקן עם סימן אזהרה), ואז Update driver > Browse my computer for drivers > Let me pick from a list of available drivers on my computer > Network adapters > Microsoft > Remote NDIS Compatible Device, ואשר. אם אין ברשימה Network adapters, השתמש ב-Have Disk ופתח את C:\\Windows\\INF\\netrndis.inf. לאחר מכן הפעל את ההתקנה שוב.',
      remote_no_ssh: 'הפעל את ההתקנה במחשב שפתח את השלט הזה: יש לו את מפתח ה-SSH של השלט.',
      remote_address_windows:
        'הפעל שוב את ההתקנה ואשר את השינוי כאשר Windows מבקשת הרשאות מנהל: רק המתאם הזה מקבל כתובת.',
      remote_address_command: 'הקצה לו כתובת במסוף ולאחר מכן הפעל שוב את ההתקנה: {command}',
      remote_ssh_silent:
        'הפעל מחדש את השלט כשהכבל USB מחובר ולאחר מכן הפעל שוב את ההתקנה: בליבה המקורית SSH דרך USB מתחיל רק כשהשלט מופעל עם הכבל מחובר.',
      remote_no_answer:
        'הפעל מחדש את השלט עם כבל USB מחובר (שלט שהוגדר עם מהדורה ישנה יותר עשוי לתת למחשב זה שום כתובת עד אז), ואז הפעל את ההתקנה שוב.',
      remote_no_answer_windows:
        'הפעל מחדש את השלט עם הכבל USB מחובר (שלט רחוק שהוגדר עם מהדורה ישנה יותר עשוי לתת למחשב זה שום כתובת עד אז), ואז הפעל את ההתקנה שוב. אם הוא עדיין לא עונה, התקן שוב את מנהל ההתקן של הרשת USB של השלט (tools/setup_remote_driver.ps1, כמנהל): הוא נותן למתאם כתובת.',
      remote_usb_access:
        'תן למחשב זה גישה לשלט (ב-Linux, כלל udev של המדריך המרוחק), ואז הפעל שוב את ההתקנה.',
      remote_plug:
        'חבר את השלט עם כבל נתונים USB ביציאה התחתונה שלו (לא עריסת הטעינה), הפעל אותו ואז הפעל שוב את ההתקנה.',
      remote_restart: 'הפעל מחדש את השלט עם כבל USB מחובר, ואז הפעל שוב את ההתקנה.',
      remote_hub_on_usb:
        'נתק את כבל ה-USB של ה-Hub, חבר את השלט עם כבל נתונים USB ביציאה התחתונה שלו, ואז הפעל שוב את ההתקנה.',

      network_conflict: 'נתק את {interfaces} (Wi-Fi, Ethernet או VPN), ואז הפעל שוב את ההתקנה.',
      network_reconnect: 'חבר מחדש את רשת ה-Wi-Fi או ה-Ethernet שלך, ואז הפעל שוב את ההתקנה.',
      remote_network_conflict:
        'נתק את {interfaces} (Wi-Fi, Ethernet או VPN), ואז הפעל שוב את ההתקנה.',
      usb_stick_images: 'השתמש בחבילת גרסה מלאה הכוללת kernel6/harmony-hub-usb.uImage.',
      usb_stick_mke2fs:
        'התקן את e2fsprogs (Linux/macOS) או השתמש בחבילת ההתקנה המלאה, ואז הפעל שוב.',
      usb_stick_no_uboot: 'הפעל שוב את ההתקנה כששחזור USB (U-Boot-NG) מופעל.',
    },
    stop: {
      killed: '{tool} הסתיים באמצע הצעד שלו',
      killed_restarted: '{tool} הסתיים באמצע צעדו; השירותים של Hub הופעלו שוב',
      killed_not_restarted:
        '{tool} הסתיים באמצע צעדו; לא ניתן היה להפעיל שוב את השירותים של Hub: הפעל /data/harmony/init.sh start ב-{ip}',
      ended: '{tool} נעצר באמצע הצעד שלו וסיים אותו',
      timeout: '{tool} לא סיים את השלב שלו בתוך {seconds} s והסתיים: ה-Hub עשוי להיות מותקן למחצה',
      killed_half: '{tool} הסתיים באמצע הצעד שלו: ה-Hub עשוי להיות מותקן למחצה',
      remote_timeout:
        '{tool} לא סיים את השלב שלו בתוך {seconds} s והסתיים: השלט עשוי להיות מותקן למחצה',
      remote_killed_half: '{tool} הסתיים באמצע השלב שלו: השלט עשוי להיות מותקן למחצה',
      uncut: 'אל תנתק: שלב זה אינו נקטע לעולם, עצירה ממתינה לסיומו',
      uncut_ended: 'השלב שאינו נקטע לעולם הסתיים',
    },

    usb_stick: {
      skipped: 'הכנת דיסק-און-קי לאתחול לא נבחרה',
      looking: 'מחפש דיסק-און-קי נשלף במחשב זה',
      none_skipped: 'לא נבחר דיסק-און-קי; ה-Hub יישאר על זיכרון הפלאש',
      cancelled_format: 'הפרמוט בוטל; הדיסק-און-קי לא שונה',
      copying: 'מעתיק את הגדרות ה-Hub וקבצי הקושחה',
      formatting: 'מפרמט את {label} כ-ext4 וכותב קבצים',
      done: 'הדיסק-און-קי מוכן לאתחול. נתק את ה-Hub ואת הדיסק, חבר אותם יחד עם רכזת USB ממונעת או כבל OTG Y, והפעל.',
    },
  },
};

export default he;
