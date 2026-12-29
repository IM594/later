use crate::reminders::{announce, answered, Reminder};
use block2::{DynBlock, RcBlock};
use objc2::rc::Retained;
use objc2::runtime::{Bool, ProtocolObject};
use objc2::{define_class, msg_send, AnyThread, DefinedClass};
use objc2_app_kit::{NSEvent, NSEventMask, NSEventPhase};
use objc2_foundation::{NSAppleEventDescriptor, NSAppleEventManager, NSArray, NSBundle, NSError, NSObject, NSObjectProtocol, NSSet, NSString};
use objc2_service_management::{SMAppService, SMAppServiceStatus};
use objc2_user_notifications::*;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;
use tauri::{AppHandle, Emitter};

// MARK: reminders

struct Ears(AppHandle);
define_class!(
    #[unsafe(super(NSObject))]
    #[name = "LaterReminders"]
    #[ivars = Ears]
    struct Answers;
    unsafe impl NSObjectProtocol for Answers {}
    unsafe impl UNUserNotificationCenterDelegate for Answers {
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(&self, _: &UNUserNotificationCenter, _: &UNNotification, done: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>) {
            done.call((UNNotificationPresentationOptions::Banner | UNNotificationPresentationOptions::List | UNNotificationPresentationOptions::Sound,));
        }
        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(&self, _: &UNUserNotificationCenter, response: &UNNotificationResponse, done: &DynBlock<dyn Fn()>) {
            answered(&self.ivars().0, &response.notification().request().identifier().to_string(), &response.actionIdentifier().to_string());
            done.call(());
        }
    }
);
unsafe impl Send for Ears {}
unsafe impl Sync for Ears {}

// Outside an app bundle there are no reminders, and asking for them ends the process.
fn center() -> Option<Retained<UNUserNotificationCenter>> {
    NSBundle::mainBundle().bundleIdentifier().map(|_| UNUserNotificationCenter::currentNotificationCenter())
}

// 0 while nobody knows, 1 for yes, 2 for no.
static ALLOWED: AtomicU8 = AtomicU8::new(0);
pub fn may_notify() -> Option<bool> {
    if let Some(center) = center() {
        center.getNotificationSettingsWithCompletionHandler(&RcBlock::new(|settings: NonNull<UNNotificationSettings>| {
            let status = unsafe { settings.as_ref() }.authorizationStatus();
            ALLOWED.store(
                if status == UNAuthorizationStatus::Authorized {
                    1
                } else if status == UNAuthorizationStatus::Denied {
                    2
                } else {
                    0
                },
                Ordering::Relaxed,
            );
        }));
    }
    match ALLOWED.load(Ordering::Relaxed) {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    }
}
pub fn ask(app: &AppHandle) {
    let Some(center) = center() else { return };
    static EARS: OnceLock<usize> = OnceLock::new();
    EARS.get_or_init(|| {
        let answers: Retained<Answers> = unsafe { msg_send![super(Answers::alloc().set_ivars(Ears(app.clone()))), init] };
        center.setDelegate(Some(ProtocolObject::from_ref(&*answers)));
        Retained::into_raw(answers) as usize
    });
    let app = app.clone();
    center.requestAuthorizationWithOptions_completionHandler(
        UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
        &RcBlock::new(move |is_allowed: Bool, _: *mut NSError| {
            ALLOWED.store(if is_allowed.as_bool() { 1 } else { 2 }, Ordering::Relaxed);
            announce(&app);
        }),
    );
}
pub fn show(_: &AppHandle, reminder: Reminder) {
    let Some(center) = center() else { return };
    let (id, words) = (NSString::from_str(if reminder.id.is_empty() { "later" } else { &reminder.id }), UNMutableNotificationContent::new());
    words.setTitle(&NSString::from_str(&reminder.title));
    words.setBody(&NSString::from_str(&reminder.body));
    words.setSound(Some(&UNNotificationSound::defaultSound()));
    if let Some(first) = &reminder.first {
        let action = |name: &str, title: &str| {
            UNNotificationAction::actionWithIdentifier_title_options(
                &NSString::from_str(name),
                &NSString::from_str(title),
                UNNotificationActionOptions::empty(),
            )
        };
        let category = UNNotificationCategory::categoryWithIdentifier_actions_intentIdentifiers_options(
            &id,
            &NSArray::from_retained_slice(&[action("first", first), action("later", "明天再说")]),
            &NSArray::new(),
            UNNotificationCategoryOptions::empty(),
        );
        center.setNotificationCategories(&NSSet::from_retained_slice(&[category]));
        words.setCategoryIdentifier(&id);
    }
    center.addNotificationRequest_withCompletionHandler(&UNNotificationRequest::requestWithIdentifier_content_trigger(&id, &words, None), None);
}
pub fn clear_all_but(open: Vec<String>) {
    let Some(center) = center() else { return };
    center.getDeliveredNotificationsWithCompletionHandler(&RcBlock::new(move |shown: NonNull<NSArray<UNNotification>>| {
        let over: Vec<_> = unsafe { shown.as_ref() }.iter().map(|note| note.request().identifier()).filter(|id| !open.contains(&id.to_string())).collect();
        if !over.is_empty() {
            UNUserNotificationCenter::currentNotificationCenter().removeDeliveredNotificationsWithIdentifiers(&NSArray::from_retained_slice(&over))
        }
    }));
}

// MARK: at login

pub fn at_login() -> bool {
    unsafe { SMAppService::mainAppService().status() == SMAppServiceStatus::Enabled }
}
pub fn log_in(is_on: bool) -> bool {
    let own = unsafe { SMAppService::mainAppService() };
    unsafe {
        if is_on {
            own.registerAndReturnError()
        } else {
            own.unregisterAndReturnError()
        }
    }
    .is_ok()
}
// The event that opened the app says who did it.
pub fn is_at_login() -> bool {
    let code = |text: &[u8; 4]| u32::from_be_bytes(*text);
    NSAppleEventManager::sharedAppleEventManager()
        .currentAppleEvent()
        .and_then(|event| unsafe {
            let word: Option<Retained<NSAppleEventDescriptor>> = msg_send![&event, paramDescriptorForKeyword: code(b"prdt")];
            word
        })
        .is_some_and(|word| word.enumCodeValue() == code(b"lgit"))
}

// MARK: the trackpad

// A page is not told when fingers leave the trackpad, so the system's own events say it.
pub fn watch_fingers(app: &AppHandle) {
    let app = app.clone();
    let watch = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
        let phase = unsafe { event.as_ref() }.phase();
        let word = if phase.contains(NSEventPhase::Began) || phase.contains(NSEventPhase::MayBegin) {
            "down"
        } else if phase.contains(NSEventPhase::Ended) || phase.contains(NSEventPhase::Cancelled) {
            "up"
        } else {
            ""
        };
        if !word.is_empty() {
            let _ = app.emit("fingers", word);
        }
        event.as_ptr()
    });
    unsafe { std::mem::forget(NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::ScrollWheel, &watch)) };
}
