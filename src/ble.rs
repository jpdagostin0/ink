//! Bluetooth worker: advertises as an ANCS consumer, pairs with the iPhone and
//! streams its notifications over the Apple Notification Center Service.

use std::{collections::HashMap, collections::HashSet, sync::Arc, time::Duration};

use anyhow::{Context as _, Result, anyhow};
use bluer::{
    Adapter, AdapterEvent, Address, Device,
    adv::{Advertisement, Type},
    agent::{Agent, ReqError, ReqResult},
    gatt::remote::Characteristic,
};
use futures::{FutureExt as _, StreamExt as _, channel::mpsc::UnboundedSender, future::BoxFuture};
use tokio::sync::{Mutex, mpsc};

use crate::{
    ancs::{self, DataSource, EventId, Response, SourceEvent},
    model::{Command, Event, Notification, PhoneInfo},
};

pub const ADVERTISED_NAME: &str = "ink";
const APPLE_COMPANY_ID: u16 = 0x004C;

type Events = UnboundedSender<Event>;
type ControlPoint = Arc<Mutex<Option<Characteristic>>>;

/// Starts the worker on its own runtime thread.
pub fn spawn(events: Events) -> mpsc::UnboundedSender<Command> {
    let (commands, receiver) = mpsc::unbounded_channel();
    std::thread::Builder::new()
        .name("bluetooth".into())
        .spawn(move || {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .expect("tokio runtime");
            runtime.block_on(async move {
                if let Err(error) = run(events.clone(), receiver).await {
                    tracing::error!("bluetooth worker failed: {error:#}");
                    let _ = events.unbounded_send(Event::Failed(format!("{error:#}")));
                }
            });
        })
        .expect("spawn bluetooth thread");
    commands
}

async fn run(events: Events, mut commands: mpsc::UnboundedReceiver<Command>) -> Result<()> {
    let session = bluer::Session::new()
        .await
        .context("Could not reach BlueZ. Is bluetoothd running?")?;
    let adapter = session
        .default_adapter()
        .await
        .context("No Bluetooth adapter found")?;
    adapter
        .set_powered(true)
        .await
        .context("Could not power on Bluetooth")?;
    adapter.set_pairable(true).await?;
    adapter.set_pairable_timeout(0).await?;
    // iOS lists accessories in Settings → Bluetooth from classic inquiry, so
    // the adapter itself has to be discoverable under our name. Pairing there
    // derives the LE keys ANCS needs.
    let restore = (
        adapter.alias().await?,
        adapter.is_discoverable().await?,
        adapter.discoverable_timeout().await?,
    );
    adapter.set_alias(ADVERTISED_NAME.into()).await?;
    adapter.set_discoverable_timeout(0).await?;
    adapter
        .set_discoverable(true)
        .await
        .context("Could not make Bluetooth discoverable")?;

    let _agent = session.register_agent(agent(events.clone())).await?;
    let _advertisement = adapter
        .advertise(Advertisement {
            advertisement_type: Type::Peripheral,
            solicit_uuids: [ancs::SERVICE].into(),
            local_name: Some(ADVERTISED_NAME.into()),
            discoverable: Some(true),
            ..Default::default()
        })
        .await
        .context("Could not start advertising")?;
    events.unbounded_send(Event::Ready {
        adapter: adapter.name().to_owned(),
    })?;

    let control_point = ControlPoint::default();
    let mut watched = HashSet::new();
    for address in adapter.device_addresses().await? {
        watch(&adapter, address, &events, &control_point, &mut watched);
    }

    let mut adapter_events = adapter.events().await?;
    loop {
        tokio::select! {
            event = adapter_events.next() => match event {
                Some(AdapterEvent::DeviceAdded(address)) => {
                    watch(&adapter, address, &events, &control_point, &mut watched)
                }
                Some(AdapterEvent::DeviceRemoved(address)) => {
                    watched.remove(&address);
                    events.unbounded_send(Event::PhoneRemoved(address))?;
                }
                Some(AdapterEvent::PropertyChanged(_)) => {}
                None => return Err(anyhow!("BlueZ went away")),
            },
            command = commands.recv() => {
                let command = match command {
                    Some(Command::Shutdown(done)) => {
                        let (alias, discoverable, timeout) = restore;
                        let _ = adapter.set_discoverable(discoverable).await;
                        let _ = adapter.set_discoverable_timeout(timeout).await;
                        let _ = adapter.set_alias(alias).await;
                        let _ = done.send(());
                        return Ok(());
                    }
                    Some(command) => command,
                    None => return Ok(()),
                };
                if let Err(error) = handle(&adapter, &control_point, command).await {
                    events.unbounded_send(Event::Notice(format!("{error:#}")))?;
                }
            }
        }
    }
}

async fn handle(adapter: &Adapter, control_point: &ControlPoint, command: Command) -> Result<()> {
    match command {
        Command::Connect(address) => adapter
            .device(address)?
            .connect()
            .await
            .context("Your iPhone did not answer. Open Bluetooth settings on it and tap “ink”."),
        Command::Disconnect(address) => Ok(adapter.device(address)?.disconnect().await?),
        Command::Forget(address) => Ok(adapter.remove_device(address).await?),
        Command::Shutdown(_) => unreachable!("handled by the worker loop"),
        Command::Perform { uid, action } => {
            let characteristic = control_point.lock().await.clone();
            let characteristic = characteristic.context("No iPhone is connected")?;
            characteristic
                .write(&ancs::perform_action(uid, action))
                .await
                .context("The iPhone refused the action")
        }
    }
}

/// Accepts pairing requests and surfaces the passkey so the user can compare it.
/// Service authorization is refused so the phone can't route audio to us.
fn agent(events: Events) -> Agent {
    fn accept(events: &Events, passkey: u32) -> BoxFuture<'static, ReqResult<()>> {
        let _ = events.unbounded_send(Event::Passkey(Some(passkey)));
        async { Ok(()) }.boxed()
    }
    let confirm = events.clone();
    let display = events;
    Agent {
        request_default: true,
        request_confirmation: Some(Box::new(move |request| accept(&confirm, request.passkey))),
        display_passkey: Some(Box::new(move |request| accept(&display, request.passkey))),
        request_authorization: Some(Box::new(|_| async { Err(ReqError::Rejected) }.boxed())),
        authorize_service: Some(Box::new(|_| async { Err(ReqError::Rejected) }.boxed())),
        ..Default::default()
    }
}

fn watch(
    adapter: &Adapter,
    address: Address,
    events: &Events,
    control_point: &ControlPoint,
    watched: &mut HashSet<Address>,
) {
    if !watched.insert(address) {
        return;
    }
    let Ok(device) = adapter.device(address) else {
        return;
    };
    let events = events.clone();
    let control_point = control_point.clone();
    tokio::spawn(async move {
        if let Err(error) = watch_device(device, events, control_point).await {
            tracing::debug!("stopped watching {address}: {error:#}");
        }
    });
}

async fn watch_device(device: Device, events: Events, control_point: ControlPoint) -> Result<()> {
    let mut changes = device.events().await?;
    let mut last = None;
    let mut session: Option<tokio::task::JoinHandle<()>> = None;
    let mut asked_to_pair = false;
    loop {
        let connected = device.is_connected().await?;
        let paired = device.is_paired().await?;
        if is_phone(&device).await {
            let info = PhoneInfo {
                address: device.address(),
                name: display_name(&device).await,
                paired,
                connected,
            };
            if last.as_ref() != Some(&info) {
                if paired && last.as_ref().is_some_and(|l: &PhoneInfo| !l.paired) {
                    events.unbounded_send(Event::Passkey(None))?;
                    let _ = device.set_trusted(true).await;
                }
                events.unbounded_send(Event::Phone(info.clone()))?;
                last = Some(info);
            }
            if connected && !paired && !asked_to_pair {
                asked_to_pair = true;
                let device = device.clone();
                tokio::spawn(async move {
                    // The iPhone usually starts pairing itself once it sees our
                    // ANCS solicitation; only nudge it if it doesn't.
                    tokio::time::sleep(Duration::from_secs(3)).await;
                    if !device.is_paired().await.unwrap_or(true)
                        && let Err(error) = device.pair().await
                    {
                        tracing::info!("pairing request failed: {error}");
                    }
                });
            }
            let running = session.as_ref().is_some_and(|task| !task.is_finished());
            if connected && paired && !running {
                session = Some(tokio::spawn(run_session(
                    device.clone(),
                    events.clone(),
                    control_point.clone(),
                )));
            }
        }
        if !connected {
            asked_to_pair = false;
            if let Some(task) = session.take() {
                task.abort();
                *control_point.lock().await = None;
                events.unbounded_send(Event::SessionEnded {
                    address: device.address(),
                })?;
            }
        }
        // GATT objects show up without a property change, so poll a little too.
        let _ = tokio::time::timeout(Duration::from_secs(2), changes.next()).await;
    }
}

async fn is_phone(device: &Device) -> bool {
    let name = device.name().await.ok().flatten().unwrap_or_default();
    if name.contains("iPhone") || name.contains("iPad") {
        return true;
    }
    if device.icon().await.ok().flatten().as_deref() == Some("phone") {
        return true;
    }
    if let Ok(Some(uuids)) = device.uuids().await
        && uuids.contains(&ancs::SERVICE)
    {
        return true;
    }
    if let Ok(Some(data)) = device.manufacturer_data().await
        && data.contains_key(&APPLE_COMPANY_ID)
        && device.is_connected().await.unwrap_or(false)
    {
        return true;
    }
    matches!(device.modalias().await, Ok(Some(m)) if m.vendor == APPLE_COMPANY_ID as u32)
}

async fn display_name(device: &Device) -> String {
    match device.alias().await {
        Ok(alias)
            if !alias.is_empty() && alias.replace('-', ":") != device.address().to_string() =>
        {
            alias
        }
        _ => "iPhone".into(),
    }
}

/// Finds the ANCS characteristics. iOS only publishes the service to bonded
/// devices, and it can appear a moment after encryption is set up.
async fn find_ancs(device: &Device) -> Result<(Characteristic, Characteristic, Characteristic)> {
    for _ in 0..30 {
        for service in device.services().await.unwrap_or_default() {
            if service.uuid().await? != ancs::SERVICE {
                continue;
            }
            let (mut source, mut control, mut data) = (None, None, None);
            for characteristic in service.characteristics().await? {
                match characteristic.uuid().await? {
                    ancs::NOTIFICATION_SOURCE => source = Some(characteristic),
                    ancs::CONTROL_POINT => control = Some(characteristic),
                    ancs::DATA_SOURCE => data = Some(characteristic),
                    _ => {}
                }
            }
            if let (Some(source), Some(control), Some(data)) = (source, control, data) {
                return Ok((source, control, data));
            }
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    Err(anyhow!(
        "Connected, but the iPhone isn't sharing notifications. On your iPhone open Settings → Bluetooth → ink (i) and turn on Share System Notifications."
    ))
}

async fn run_session(device: Device, events: Events, control_point: ControlPoint) {
    let address = device.address();
    if let Err(error) = session(&device, &events, &control_point).await {
        tracing::warn!("ANCS session with {address} ended: {error:#}");
        let _ = events.unbounded_send(Event::Notice(format!("{error:#}")));
    }
    *control_point.lock().await = None;
    let _ = events.unbounded_send(Event::SessionEnded { address });
}

async fn session(device: &Device, events: &Events, control_point: &ControlPoint) -> Result<()> {
    let (source, control, data) = find_ancs(device).await?;
    // Subscribe to the data source first so no response can be missed.
    let mut data_stream = Box::pin(data.notify().await.context("Subscribing to Data Source")?);
    let mut source_stream = Box::pin(
        source
            .notify()
            .await
            .context("Subscribing to Notification Source")?,
    );
    *control_point.lock().await = Some(control.clone());
    events.unbounded_send(Event::SessionStarted {
        address: device.address(),
        name: display_name(device).await,
    })?;

    let mut reassembler = DataSource::default();
    let mut pending = HashMap::new();
    let mut apps = HashSet::new();
    loop {
        tokio::select! {
            value = source_stream.next() => {
                let Some(value) = value else { return Ok(()) };
                let Some(event) = SourceEvent::parse(&value) else { continue };
                match event.event {
                    EventId::Removed => {
                        pending.remove(&event.uid);
                        events.unbounded_send(Event::NotificationRemoved(event.uid))?;
                    }
                    EventId::Added | EventId::Modified => {
                        pending.insert(event.uid, event);
                        if let Err(error) = control.write(&ancs::get_notification_attributes(event.uid)).await {
                            tracing::debug!("attributes for {} unavailable: {error}", event.uid);
                            pending.remove(&event.uid);
                        }
                    }
                }
            }
            value = data_stream.next() => {
                let Some(value) = value else { return Ok(()) };
                for response in reassembler.push(&value) {
                    match response {
                        Response::Notification(attributes) => {
                            let Some(event) = pending.remove(&attributes.uid) else { continue };
                            if apps.insert(attributes.app_id.clone()) && !attributes.app_id.is_empty() {
                                let _ = control.write(&ancs::get_app_attributes(&attributes.app_id)).await;
                            }
                            events.unbounded_send(Event::Notification(Notification {
                                uid: attributes.uid,
                                category: event.category,
                                flags: event.flags,
                                app_id: attributes.app_id,
                                title: attributes.title,
                                subtitle: attributes.subtitle,
                                message: attributes.message,
                                date: attributes.date,
                                positive_label: attributes.positive_label,
                                negative_label: attributes.negative_label,
                            }))?;
                        }
                        Response::App { app_id, display_name } => {
                            events.unbounded_send(Event::AppName { app_id, name: display_name })?;
                        }
                    }
                }
            }
        }
    }
}
