//! Мост к JVM для Android-клиента.
//!
//! Мост живёт в ядре, а не в отдельной библиотеке. Причина: динамический
//! загрузчик открывает библиотеки через `System.loadLibrary` с флагом
//! `RTLD_LOCAL`, поэтому символы из первой библиотеки не видны второй.
//! Лишние `--unresolved-symbols=ignore-all` разрешали только линковку, а на
//! устройстве падало с `UnsatisfiedLinkError`.
//!
//! Одна библиотека снимает класс ошибок целиком: и CMake, и порядок загрузки,
//! и зависимость от того, что вторая `.so` оказалась рядом.
//!
//! Модуль собирается только под Android: на десктопе его не существует.

use jni::objects::{JByteArray, JClass, JIntArray, JLongArray, JString};
use jni::sys::{jboolean, jint, jlong};
use jni::JNIEnv;

use crate::abi_transport::DEVICE_ID_BYTES;
use crate::{
    fl_device_id, fl_init, fl_keys_blob_len, fl_keys_create, fl_keys_device_id,
    fl_keys_fingerprint, fl_keys_load, fl_transport_lan_start, fl_transport_poll,
    fl_transport_port, fl_verify_signature, FlHandle, FlTransEvent, FL_EV_STATE, FL_OK,
    PUBLIC_KEYS_LEN,
};

// Длина идентификатора приходит из bi_transport, а не пишется числом.
//
// clippy для хоста его **не проверяют**: ошибка всплыла бы только на CI.
// Расхождение с числом в структуре события дало бы не ошибку сборки, а тихо
// испорченные данные — худший вид поломки.

/// `jni` работает со знаковыми байтами: это тип Android, а не наш выбор.
///
/// Приведение делается в одном месте, чтобы в коде моста не было разнобоя
/// между тем, что считает Rust, и тем, что ждёт JVM.
fn to_signed(bytes: &[u8]) -> Vec<i8> {
    bytes.iter().map(|b| *b as i8).collect()
}

/// Генерирует ключи устройства.
///
/// В имени символа подчёркивание пакета `naua_braidwork` заменено на `_1`.
/// JNI требует именно так: в имени класса подчёркивание означает экранирование
/// следующего символа, поэтому обычное `naua_braidwork` ищется как
/// `naua_1braidwork` и не совпадает ни с одним экспортируемым символом.
///
/// Экранирование нашло применение на живом устройстве: `UnsatisfiedLinkError`
/// со списком всех трёх имён, которые JVM перебирал.
///
/// Имена методов обязаны совпадать с тем, что объявлено в `BraidworkCore.kt`.
/// При переименовании метода в Kotlin править нужно здесь же, иначе будет
/// `UnsatisfiedLinkError` с невнятным текстом.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeInit<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    out_public: JByteArray<'local>,
    out_len: JIntArray<'local>,
) -> jint {
    let mut buffer = vec![0u8; PUBLIC_KEYS_LEN];
    let mut len = 0usize;

    let status = unsafe { fl_init(buffer.as_mut_ptr(), &mut len) };
    if status != FL_OK {
        return status;
    }

    if env
        .set_byte_array_region(&out_public, 0, &to_signed(&buffer[..len]))
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }
    if env
        .set_int_array_region(&out_len, 0, &[len as jint])
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }

    FL_OK
}

/// Создаёт новый набор ключей и отдаёт файл для сохранения.
///
/// Вызывается ровно один раз за жизнь устройства. При следующем запуске клиент
/// обязан отдать сохранённые байты в `nativeKeysLoad`: второй вызов создал бы
/// другое устройство с другим `device_id`, и всё накопленное доверие исчезло бы
/// без единого сообщения.
///
/// Экранирование подчёркивания объяснено у `nativeInit`.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeKeysCreate<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    out_blob: JByteArray<'local>,
    out_public: JByteArray<'local>,
) -> jint {
    let mut blob = vec![0u8; fl_keys_blob_len()];
    let mut public = vec![0u8; PUBLIC_KEYS_LEN];

    let status = unsafe { fl_keys_create(blob.as_mut_ptr(), public.as_mut_ptr()) };
    if status != FL_OK {
        return status;
    }

    if env
        .set_byte_array_region(&out_blob, 0, &to_signed(&blob))
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }
    if env
        .set_byte_array_region(&out_public, 0, &to_signed(&public))
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }

    FL_OK
}

/// Загружает ключи из сохранённого файла.
///
/// Возвращает `FL_ERR_STORAGE`, если файл нечитаем. Клиент обязан показать это
/// пользователю и не создавать новые ключи: подмена ключей молча уничтожила бы
/// доверие ко всем ранее сопряжённым устройствам.
///
/// Экранирование подчёркивания объяснено у `nativeInit`.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeKeysLoad<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    blob: JByteArray<'local>,
    out_public: JByteArray<'local>,
) -> jint {
    let stored = match env.convert_byte_array(&blob) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_STORAGE,
    };

    let mut public = vec![0u8; PUBLIC_KEYS_LEN];
    let status = unsafe { fl_keys_load(stored.as_ptr(), stored.len(), public.as_mut_ptr()) };
    if status != FL_OK {
        return status;
    }

    if env
        .set_byte_array_region(&out_public, 0, &to_signed(&public))
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }

    FL_OK
}

/// Собственный отпечаток ключа подписи: см. `fl_keys_fingerprint` в `lib.rs`.
///
/// Приватные ключи наружу не отдаются: наружу уходит только строка, которую
/// человек читает вслух соседу.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeKeysFingerprint<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    blob: JByteArray<'local>,
    out_fp: JByteArray<'local>,
    out_len: JIntArray<'local>,
) -> jint {
    let stored = match env.convert_byte_array(&blob) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_STORAGE,
    };

    let mut buffer = vec![0u8; crate::FINGERPRINT_MAX];
    let mut len = 0usize;

    let status = unsafe {
        fl_keys_fingerprint(stored.as_ptr(), stored.len(), buffer.as_mut_ptr(), &mut len)
    };
    if status != FL_OK {
        return status;
    }

    if env
        .set_byte_array_region(&out_fp, 0, &to_signed(&buffer[..len]))
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }
    if env
        .set_int_array_region(&out_len, 0, &[len as jint])
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }

    FL_OK
}

/// Идентификатор устройства из сохранённого файла ключей.
///
/// Приватные ключи наружу не отдаются и в память клиента не попадают.
/// Экранирование подчёркивания объяснено у `nativeInit`.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeKeysDeviceId<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    blob: JByteArray<'local>,
    out_id: JByteArray<'local>,
    out_len: JIntArray<'local>,
) -> jint {
    let stored = match env.convert_byte_array(&blob) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_STORAGE,
    };

    let mut buffer = vec![0u8; crate::DEVICE_ID_MAX];
    let mut len = 0usize;

    let status =
        unsafe { fl_keys_device_id(stored.as_ptr(), stored.len(), buffer.as_mut_ptr(), &mut len) };
    if status != FL_OK {
        return status;
    }

    if env
        .set_byte_array_region(&out_id, 0, &to_signed(&buffer[..len]))
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }
    if env
        .set_int_array_region(&out_len, 0, &[len as jint])
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }

    FL_OK
}

/// Вычисляет `device_id` по публичному ключу подписи.
///
/// Экранирование подчёркивания объяснено у `nativeInit`.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeDeviceId<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    signing_public: JByteArray<'local>,
    out_id: JByteArray<'local>,
    out_len: JIntArray<'local>,
) -> jint {
    let signing = match env.convert_byte_array(&signing_public) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };
    let key: [u8; 32] = match signing.as_slice().try_into() {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };

    let mut buffer = vec![0u8; crate::DEVICE_ID_MAX];
    let mut len = 0usize;

    let status = unsafe { fl_device_id(key.as_ptr(), buffer.as_mut_ptr(), &mut len) };
    if status != FL_OK {
        return status;
    }

    if env
        .set_byte_array_region(&out_id, 0, &to_signed(&buffer[..len]))
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }
    if env
        .set_int_array_region(&out_len, 0, &[len as jint])
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }

    FL_OK
}

/// Проверяет подпись рукопожатия.
///
/// Экранирование подчёркивания объяснено у `nativeInit`.
///
/// Вызывается на каждом соединении, поэтому кешировать результат нельзя:
/// кеш означал бы, что поддеванное устройство пройдёт один раз.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeVerifySignature<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    signing_public: JByteArray<'local>,
    tape: JByteArray<'local>,
    signature: JByteArray<'local>,
) -> jint {
    let signing = match env.convert_byte_array(&signing_public) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };
    let message = match env.convert_byte_array(&tape) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };
    let sig = match env.convert_byte_array(&signature) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };

    let key: [u8; 32] = match signing.as_slice().try_into() {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };
    let sign: [u8; 64] = match sig.as_slice().try_into() {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };

    unsafe { fl_verify_signature(key.as_ptr(), message.as_ptr(), message.len(), sign.as_ptr()) }
}

/// Поднимает канал локальной сети.
///
/// Экранирование подчёркивания объяснено у `nativeInit`.
///
/// # Привязка по порядку
///
/// Дальше идут четыре функции: `nativeTransportPoll`, `nativeTransportPort`,
/// `nativeTransportStop`, `nativeTransportFree`. Имена в Kotlin и здесь должны
/// совпадать побуквенно, иначе `UnsatisfiedLinkError`.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeTransportStart<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    blob: JByteArray<'local>,
    name: JByteArray<'local>,
    platform: JByteArray<'local>,
    device_kind: JByteArray<'local>,
    port: jint,
    out_handle: JLongArray<'local>,
) -> jint {
    let keys = match env.convert_byte_array(&blob) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_STORAGE,
    };
    let имя = match env.convert_byte_array(&name) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };

    let платформа = env.convert_byte_array(&platform).unwrap_or_default();

    // Тип устройства — тоже от клиента, и он может быть неизвестен. Пустой массив
    // честно доедет до объявления, и напарник покажет «неизвестно», а не ноутбук.
    let тип_устройства = env.convert_byte_array(&device_kind).unwrap_or_default();

    let mut handle = FlHandle(0);
    let status = unsafe {
        fl_transport_lan_start(
            keys.as_ptr(),
            keys.len(),
            имя.as_ptr(),
            имя.len(),
            платформа.as_ptr(),
            платформа.len(),
            тип_устройства.as_ptr(),
            тип_устройства.len(),
            port.clamp(0, u16::MAX as jint) as u16,
            &mut handle,
        )
    };
    if status != FL_OK {
        return status;
    }

    if env
        .set_long_array_region(&out_handle, 0, &[handle.0 as jlong])
        .is_err()
    {
        // Хэндл уже выдан и реестр его держит. Отдать его наружу нечем, но
        // освободить надо: иначе клиент не знает, что транспорт жив, и слот
        // останется занят до перезапуска процесса.
        let _ = crate::fl_transport_free(handle);
        return crate::FL_ERR_INTERNAL;
    }

    FL_OK
}

/// Забирает события транспорта.
///
/// События отдаются **параллельными массивами**, а не структурой: клиент на
/// Android разместил бы `FlTransEvent` у себя и получил бы две копии её
/// раскладки — в Rust и в Kotlin. Расхождение выглядело бы как «события приходят
/// с мусором», и искать пришлось бы в интерфейсе, а не в ядре. Так раскладка
/// знает только Rust.
///
/// Соответствие полей и событий:
///
/// * `out_type`    — что произошло, одно из `FL_EV_*`;
/// * `out_conn`    — хэндл соединения, ноль там, где соединения нет;
/// * `out_kind`    — тип сообщения для `FL_EV_FRAME` **или** состояние
///                   транспорта для `FL_EV_STATE`. Одновременно они не нужны:
///                   у кадра есть тип, у состояния его нет;
/// * `out_aux`     — порт напарника для `FL_EV_DISCOVERED` **или** код ошибки
///                   для `FL_EV_NOTICE`. По той же причине не одновременно;
/// * `out_device`  — 16 байт идентификатора для `FL_EV_DISCOVERED`, иначе нули;
/// * `out_off`     — смещение тела в `out_payload`;
/// * `out_plen`    — длина тела, столько же элементов, сколько событий;
/// * `out_payload` — тела кадров подряд.
///
/// Экранирование подчёркивания объяснено у `nativeInit`.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeTransportPoll<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    out_type: JIntArray<'local>,
    out_conn: JLongArray<'local>,
    out_kind: JIntArray<'local>,
    out_aux: JIntArray<'local>,
    out_device: JByteArray<'local>,
    out_ip: JByteArray<'local>,
    out_off: JIntArray<'local>,
    out_plen: JIntArray<'local>,
    out_payload: JByteArray<'local>,
    out_count: JIntArray<'local>,
) -> jint {
    // Мест под события: клиент решает сам, сколько ему нужно. Больше, чем он
    // приготовил, ядро не пишет — писать мимо чужого массива нельзя.
    let максимум = match env.get_array_length(&out_type) {
        Ok(v) => v as usize,
        Err(_) => return crate::FL_ERR_INTERNAL,
    };
    // Длины тел обязаны быть столько же, сколько событий: без них второе тело
    // пришло бы с конца буфера, и клиент отдал бы чужой кадр.
    match env.get_array_length(&out_plen) {
        Ok(v) if v as usize == максимум => {}
        _ => return crate::FL_ERR_INTERNAL,
    }
    let мест_под_тела = match env.get_array_length(&out_payload) {
        Ok(v) => v as usize,
        Err(_) => return crate::FL_ERR_INTERNAL,
    };

    let mut типы = vec![0i32; максимум];
    let mut коннекты = vec![0i64; максимум];
    let mut виды = vec![0i32; максимум];
    let mut вспомогательные = vec![0i32; максимум];
    let mut идентификаторы = vec![0i8; максимум * DEVICE_ID_BYTES];
    let mut адреса = vec![0i8; максимум * 4];
    let mut смещения = vec![0i32; максимум];
    let mut длины = vec![0i32; максимум];
    let mut тела = vec![0u8; мест_под_тела];
    let mut событий = vec![FlTransEvent::default(); максимум];

    let mut count = 0usize;
    let mut used = 0usize;

    let status = unsafe {
        fl_transport_poll(
            FlHandle(handle as u64),
            if максимум == 0 {
                std::ptr::null_mut()
            } else {
                событий.as_mut_ptr()
            },
            максимум,
            if мест_под_тела == 0 {
                std::ptr::null_mut()
            } else {
                тела.as_mut_ptr()
            },
            мест_под_тела,
            &mut count,
            &mut used,
        )
    };
    if status != FL_OK {
        return status;
    }

    // Разбор раскладки — здесь, а не в клиенте.
    for (i, событие) in событий.iter().take(count).enumerate() {
        типы[i] = событие.event_type as i32;
        коннекты[i] = событие.conn as i64;
        // Состояние и тип сообщения не встречаются вместе, поэтому делят поле.
        виды[i] = if событие.event_type == FL_EV_STATE {
            событие.state as i32
        } else {
            событие.kind as i32
        };
        вспомогательные[i] = if событие.event_type == crate::FL_EV_NOTICE {
            событие.error
        } else {
            событие.port as i32
        };
        for j in 0..4usize {
            адреса[i * 4 + j] = событие.ipv4[j] as i8;
        }
        смещения[i] = событие.payload_off as i32;
        длины[i] = событие.payload_len as i32;

        // Идентификатор в структуре лежит u32 в младшем порядке, по четыре
        // байта на каждый. Раскладку знает только этот файл: в Kotlin её нет.
        //
        // Размеры взяты у DEVICE_ID_BYTES, а не написаны числами: при
        // расширении поля здесь и в Kotlin разошлись бы молча, а ошибка
        // была бы в данных, а не в сборке.
        let блок = i * DEVICE_ID_BYTES;
        for k in 0..(DEVICE_ID_BYTES / 4) {
            let октет = событие.device_id[k].to_le_bytes();
            for j in 0..4usize {
                идентификаторы[блок + k * 4 + j] = октет[j] as i8;
            }
        }
    }

    // Идентификатор значим только для обнаружения: у остальных событий он нулей.
    //
    // Адрес, в отличие от него, заполняется почти у всех событий соединения:
    // без него входящее соединение невозможно связать с устройством из списка,
    // а при закрытии нечего показать, кроме «соединение закрыто». Нули у
    // событий, у которых адреса нет вовсе, и клиент это различает.
    if env
        .set_byte_array_region(&out_device, 0, &идентификаторы[..count * DEVICE_ID_BYTES])
        .is_err()
        || env
            .set_byte_array_region(&out_ip, 0, &адреса[..count * 4])
            .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }

    if env
        .set_int_array_region(&out_type, 0, &типы[..count])
        .is_err()
        || env
            .set_long_array_region(&out_conn, 0, &коннекты[..count])
            .is_err()
        || env
            .set_int_array_region(&out_kind, 0, &виды[..count])
            .is_err()
        || env
            .set_int_array_region(&out_aux, 0, &вспомогательные[..count])
            .is_err()
        || env
            .set_int_array_region(&out_off, 0, &смещения[..count])
            .is_err()
        || env
            .set_int_array_region(&out_plen, 0, &длины[..count])
            .is_err()
        || env
            .set_int_array_region(&out_count, 0, &[count as i32])
            .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }

    if used > 0
        && env
            .set_byte_array_region(&out_payload, 0, &to_signed(&тела[..used]))
            .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }

    FL_OK
}

/// Подключается к устройству в локальной сети.
///
/// Экранирование подчёркивания объяснено у `nativeInit`.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeTransportConnect<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    ipv4: JByteArray<'local>,
    port: jint,
    out_conn: JLongArray<'local>,
) -> jint {
    let адрес = match env.convert_byte_array(&ipv4) {
        Ok(v) if v.len() == 4 => v,
        Ok(_) => return crate::FL_ERR_INVALID_ARG,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };

    let mut conn = FlHandle(0);
    // Порт ограничивается здесь, а не в клиенте: клиент мог бы прислать
    // отрицательное число, и `as u16` тихо превратил бы его в 65 тысяч.
    if !(1..=u16::MAX as jint).contains(&port) {
        return crate::FL_ERR_INVALID_ARG;
    }

    let status = unsafe {
        crate::fl_transport_connect(
            FlHandle(handle as u64),
            адрес.as_ptr(),
            port as u16,
            &mut conn,
        )
    };
    if status != FL_OK {
        return status;
    }

    if env
        .set_long_array_region(&out_conn, 0, &[conn.0 as jlong])
        .is_err()
    {
        // Соединение уже создано и держится в транспорте. Отдать хэндл нечем, а
        // оставить соединение жить — значит забыть про него навсегда: сокет
        // останется открытым до конца процесса.
        crate::fl_transport_conn_close(FlHandle(handle as u64), conn.0);
        return crate::FL_ERR_INTERNAL;
    }

    FL_OK
}

/// Отправляет готовый кадр в соединение.
///
/// Первая отправка через шифрованный канал. До сих пор `fl_transport_send`
/// существовал в C ABI, но до клиента не доходил: отправлять было нечем, и
/// канал поднимался, оставаясь пустым.
///
/// На входе целый кадр из `fl_heartbeat_build` или `fl_clipboard_build`, а не
/// тело. Тип сообщения объявляется один раз, в своём заголовке: иначе
/// получателю пришлось бы угадывать его по содержимому.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeTransportSend<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    conn: jlong,
    frame: JByteArray<'local>,
) -> jint {
    let bytes = match env.convert_byte_array(&frame) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };

    unsafe {
        crate::fl_transport_send(
            FlHandle(handle as u64),
            conn as u64,
            bytes.as_ptr(),
            bytes.len(),
        )
    }
}

/// Возвращает размер очереди неотправленных данных соединения (в байтах).
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeTransportOutboxLen<
    'local,
>(
    _env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    conn: jlong,
) -> jlong {
    let mut out_len = 0usize;
    let status = unsafe {
        crate::fl_transport_outbox_len(
            FlHandle(handle as u64),
            conn as u64,
            &mut out_len as *mut usize,
        )
    };
    if status == crate::FL_OK {
        out_len as jlong
    } else {
        0
    }
}

/// Собирает кадр `Heartbeat` из настоящих значений устройства.
///
/// Ошибка возвращается кодом, а не пустым массивом: молчаливая пустота была бы
/// неотличима от «сообщение не собралось», и отправка выглядела бы успешной.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeHeartbeatBuild<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    unix_time_ms: jlong,
    battery_percent: jint,
    charging: jboolean,
    out: JByteArray<'local>,
    out_len: JIntArray<'local>,
) -> jint {
    if out_len.is_null() {
        return crate::FL_ERR_INVALID_ARG;
    }
    // Заряд вне 0..100 отвергается в ядре, а не здесь: проверка в двух местах
    // разъехалась бы при первом же изменении границы.
    let mut мест = match env.get_array_length(&out) {
        Ok(v) => v as usize,
        Err(_) => return crate::FL_ERR_INTERNAL,
    };
    let mut буфер = vec![0u8; мест.max(1)];

    let status = unsafe {
        crate::fl_heartbeat_build(
            unix_time_ms as u64,
            // Отрицательный заряд превращается в огромное число и отвергается
            // ядром тем же правилом, что и 101. Подстраховывать здесь нечем:
            // проверка в двух местах разъехалась бы при первом же изменении
            // границы, и одна из них осталась бы старой.
            battery_percent as u32,
            // `jboolean` — это `u8`, и `bool::from(u8)` не существует.
            // Ненулевое значение означает истину, как и в самом JNI.
            charging != 0,
            буфер.as_mut_ptr(),
            &mut мест,
        )
    };
    if status != FL_OK {
        return status;
    }

    let срез = буфер[..мест.min(буфер.len())].to_vec();
    if env
        .set_byte_array_region(&out, 0, &to_signed(&срез))
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }
    if env
        .set_int_array_region(&out_len, 0, &[мест as jint])
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }

    FL_OK
}

/// Разбирает тело `Heartbeat` в значения для показа.
///
/// Кладёт в `out` три числа: время, заряд, зарядка (1 или 0). Непризнанное тело
/// даёт ненулевой код, а не исключение: чужое сообщение не должно ронять цикл
/// опроса событий, иначе одно незнакомое сообщение остановило бы всю связь.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeHeartbeatRead<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    body: JByteArray<'local>,
    out: JLongArray<'local>,
) -> jint {
    let bytes = match env.convert_byte_array(&body) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };

    let mut время = 0u64;
    let mut заряд = 0u32;
    let mut зарядка = 0u32;
    let status = unsafe {
        crate::fl_heartbeat_read(
            bytes.as_ptr(),
            bytes.len(),
            &mut время,
            &mut заряд,
            &mut зарядка,
        )
    };
    if status != FL_OK {
        return status;
    }

    let числа = [время as jlong, заряд as jlong, зарядка as jlong];
    if env.set_long_array_region(&out, 0, &числа).is_err() {
        return crate::FL_ERR_INTERNAL;
    }

    FL_OK
}

/// Собирает кадр `ClipboardContent` из содержимого буфера.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeClipboardBuild<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    content: JByteArray<'local>,
    mime_type: JString<'local>,
    out: JByteArray<'local>,
    out_len: JIntArray<'local>,
) -> jint {
    if out_len.is_null() {
        return crate::FL_ERR_INVALID_ARG;
    }
    let текст = match env.convert_byte_array(&content) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };
    // Тип содержимого — ASCII по определению («text/plain»), поэтому
    // преобразование в строку безопасно. Содержимое сюда не попадает: оно идёт
    // байтами и проверяется на UTF-8 в ядре.
    let mime: String = match env.get_string(&mime_type) {
        Ok(s) => s.into(),
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };

    let mut мест = match env.get_array_length(&out) {
        Ok(v) => v as usize,
        Err(_) => return crate::FL_ERR_INTERNAL,
    };
    let mut буфер = vec![0u8; мест.max(1)];

    let status = unsafe {
        crate::fl_clipboard_build(
            текст.as_ptr(),
            текст.len(),
            mime.as_ptr(),
            mime.len(),
            буфер.as_mut_ptr(),
            &mut мест,
        )
    };
    if status != FL_OK {
        return status;
    }

    let срез = буфер[..мест.min(буфер.len())].to_vec();
    if env
        .set_byte_array_region(&out, 0, &to_signed(&срез))
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }
    if env
        .set_int_array_region(&out_len, 0, &[мест as jint])
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }

    FL_OK
}

/// Разбирает тело `ClipboardContent` в содержимое и тип.
///
/// Буферы выделяет клиент, длины приходят в отдельные массивы. Ненулевой код
/// означает «тело не то», а не «связь плохая».
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeClipboardRead<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    body: JByteArray<'local>,
    out_content: JByteArray<'local>,
    out_content_len: JIntArray<'local>,
    out_mime: JByteArray<'local>,
    out_mime_len: JIntArray<'local>,
) -> jint {
    if out_content_len.is_null() || out_mime_len.is_null() {
        return crate::FL_ERR_INVALID_ARG;
    }
    let bytes = match env.convert_byte_array(&body) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };

    let содержимое_cap = match env.get_array_length(&out_content) {
        Ok(v) => v as usize,
        Err(_) => return crate::FL_ERR_INTERNAL,
    };
    let mime_cap = match env.get_array_length(&out_mime) {
        Ok(v) => v as usize,
        Err(_) => return crate::FL_ERR_INTERNAL,
    };
    let mut содержимое = vec![0u8; содержимое_cap.max(1)];
    let mut mime = vec![0u8; mime_cap.max(1)];
    let mut длина = 0usize;
    let mut mime_len = 0usize;

    let status = unsafe {
        crate::fl_clipboard_read(
            bytes.as_ptr(),
            bytes.len(),
            содержимое.as_mut_ptr(),
            содержимое_cap,
            &mut длина,
            mime.as_mut_ptr(),
            mime_cap,
            &mut mime_len,
        )
    };
    if status != FL_OK {
        return status;
    }

    let тело = содержимое[..длина.min(содержимое.len())].to_vec();
    let тип = mime[..mime_len.min(mime.len())].to_vec();
    if env
        .set_byte_array_region(&out_content, 0, &to_signed(&тело))
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }
    if env
        .set_byte_array_region(&out_mime, 0, &to_signed(&тип))
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }
    if env
        .set_int_array_region(out_content_len, 0, &[длина as jint])
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }
    if env
        .set_int_array_region(out_mime_len, 0, &[mime_len as jint])
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }

    FL_OK
}
/// Собирает кадр из готового protobuf-тела.
///
/// Клиент не собирает заголовок сам: раскладку заголовка знает только ядро, а
/// второй разборщик рано или поздно разошёлся бы с первым. Поломка выглядела бы
/// как «устройство не отвечает», и искать пришлось бы в интерфейсе.
///
/// Экранирование подчёркивания объяснено у `nativeInit`.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeFrameEncode<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    kind: jint,
    flags: jint,
    body: JByteArray<'local>,
    out: JByteArray<'local>,
    out_len: JIntArray<'local>,
) -> jint {
    let тело = match env.convert_byte_array(&body) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };

    // Клиент сообщает, сколько мест он приготовил, и ядро проверяет это само:
    // довериться длине из Kotlin значило бы поверить, что клиент ошибся лучше
    // него самого.
    let мест = match env.get_array_length(&out) {
        Ok(v) => v as usize,
        Err(_) => return crate::FL_ERR_INTERNAL,
    };
    let mut буфер = vec![0u8; мест];
    let mut len = мест;

    let status = unsafe {
        crate::fl_frame_encode(
            kind as u32,
            flags as u16,
            тело.as_ptr(),
            тело.len(),
            буфер.as_mut_ptr(),
            &mut len,
        )
    };
    if status != FL_OK {
        // Ядро сообщило нужную длину в out_len: клиент перевыделит и позовёт
        // снова. Молча обрезанный кадр хуже отказа — клиент отправил бы
        // половину файла и счёл бы передачу успешной.
        if env
            .set_int_array_region(&out_len, 0, &[len as jint])
            .is_err()
        {
            return crate::FL_ERR_INTERNAL;
        }
        return status;
    }

    if env
        .set_byte_array_region(&out, 0, &to_signed(&буфер[..len]))
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }
    if env
        .set_int_array_region(&out_len, 0, &[len as jint])
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }

    FL_OK
}
/// Порт, на котором транспорт принимает соединения.
///
/// Ноль означает «транспорта нет».
///
/// Экранирование подчёркивания объяснено у `nativeInit`.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeTransportPort<'local>(
    _env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
) -> jint {
    fl_transport_port(FlHandle(handle as u64)) as jint
}

/// Останавливает и освобождает транспорт.
///
/// Экранирование подчёркивания объяснено у `nativeInit`.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeTransportStop<'local>(
    _env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
) -> jint {
    crate::fl_transport_stop(FlHandle(handle as u64))
}

/// Освобождает транспорт.
///
/// Экранирование подчёркивания объяснено у `nativeInit`.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeTransportFree<'local>(
    _env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
) -> jint {
    crate::fl_transport_free(FlHandle(handle as u64))
}

/// Транспорт жив, если он зарегистрирован в ядре.
///
/// Отдельный вызов, потому что порт и состояние читаются у уже освобождённого
/// хэндла как у чужого, и клиент отличил бы «освободил» от «ещё работает» только
/// по тому, что счётчик у него сошёлся. Счётчик — это его собственное
/// предположение, а ядро знает точно.
///
/// Экранирование подчёркивания объяснено у `nativeInit`.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeTransportAlive<'local>(
    _env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
) -> jint {
    match crate::fl_transport_port(FlHandle(handle as u64)) {
        0 => 0,
        _ => 1,
    }
}

/// Закрывает конкретное соединение `conn` внутри транспорта `handle`.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeTransportConnClose<
    'local,
>(
    _env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    conn: jlong,
) -> jint {
    crate::fl_transport_conn_close(FlHandle(handle as u64), conn as u64)
}

/// Возвращает состояние конкретного соединения `conn` внутри транспорта `handle`:
/// `FL_CONN_UNKNOWN` (0), `FL_CONN_HANDSHAKING` (1), `FL_CONN_READY` (2),
/// `FL_CONN_CLOSED` (3) или `FL_CONN_NO_TRANSPORT` (4).
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeTransportConnState<
    'local,
>(
    _env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    conn: jlong,
) -> jint {
    crate::fl_transport_conn_state(FlHandle(handle as u64), conn as u64) as jint
}

/// Копирует 32-байтный статический ключ удалённой стороны (Noise XX) в `out_key`.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeTransportConnRemoteStatic<
    'local,
>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    conn: jlong,
    out_key: JByteArray<'local>,
) -> jint {
    let cap = match env.get_array_length(&out_key) {
        Ok(len) if len >= 32 => len as usize,
        _ => return crate::FL_ERR_INVALID_ARG,
    };
    let mut buf = [0u8; 32];
    let status = unsafe {
        crate::fl_transport_conn_remote_static(
            FlHandle(handle as u64),
            conn as u64,
            buf.as_mut_ptr(),
            cap.min(buf.len()),
        )
    };
    if status != FL_OK {
        return status;
    }
    if env
        .set_byte_array_region(&out_key, 0, &to_signed(&buf))
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }
    FL_OK
}

/// Размер структуры события — клиент сверяет его со своим, чтобы замететь
/// расхождение версий заголовка.
///
/// Экранирование подчёркивания объяснено у `nativeInit`.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeEventSize<'local>(
    _env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> jint {
    crate::fl_transport_event_size() as jint
}

/// Собирает кадр `FileOffer`.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeFileOfferBuild<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    transfer_id: JByteArray<'local>,
    file_name: JString<'local>,
    total_size: jlong,
    total_hash: JByteArray<'local>,
    out: JByteArray<'local>,
    out_len: JIntArray<'local>,
) -> jint {
    if out_len.is_null() {
        return crate::FL_ERR_INVALID_ARG;
    }
    let tid = match env.convert_byte_array(&transfer_id) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };
    let name: String = match env.get_string(&file_name) {
        Ok(s) => s.into(),
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };
    let hash = match env.convert_byte_array(&total_hash) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };

    let mut мест = match env.get_array_length(&out) {
        Ok(v) => v as usize,
        Err(_) => return crate::FL_ERR_INTERNAL,
    };
    let mut буфер = vec![0u8; мест.max(1)];

    let status = unsafe {
        crate::fl_file_offer_build(
            tid.as_ptr(),
            tid.len(),
            name.as_ptr(),
            name.len(),
            total_size as u64,
            hash.as_ptr(),
            hash.len(),
            буфер.as_mut_ptr(),
            &mut мест,
        )
    };
    if status != FL_OK {
        return status;
    }

    let срез = буфер[..мест.min(буфер.len())].to_vec();
    if env
        .set_byte_array_region(&out, 0, &to_signed(&срез))
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }
    if env
        .set_int_array_region(&out_len, 0, &[мест as jint])
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }

    FL_OK
}

/// Разбирает тело `FileOffer`.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeFileOfferRead<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    body: JByteArray<'local>,
    out_transfer_id: JByteArray<'local>,
    out_transfer_id_len: JIntArray<'local>,
    out_file_name: JByteArray<'local>,
    out_file_name_len: JIntArray<'local>,
    out_total_size: JLongArray<'local>,
    out_total_hash: JByteArray<'local>,
    out_total_hash_len: JIntArray<'local>,
) -> jint {
    if out_transfer_id_len.is_null()
        || out_file_name_len.is_null()
        || out_total_size.is_null()
        || out_total_hash_len.is_null()
    {
        return crate::FL_ERR_INVALID_ARG;
    }
    let bytes = match env.convert_byte_array(&body) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };

    let tid_cap = match env.get_array_length(&out_transfer_id) {
        Ok(v) => v as usize,
        Err(_) => return crate::FL_ERR_INTERNAL,
    };
    let name_cap = match env.get_array_length(&out_file_name) {
        Ok(v) => v as usize,
        Err(_) => return crate::FL_ERR_INTERNAL,
    };
    let hash_cap = match env.get_array_length(&out_total_hash) {
        Ok(v) => v as usize,
        Err(_) => return crate::FL_ERR_INTERNAL,
    };

    let mut tid_buf = vec![0u8; tid_cap.max(1)];
    let mut name_buf = vec![0u8; name_cap.max(1)];
    let mut hash_buf = vec![0u8; hash_cap.max(1)];
    let mut tid_len = 0usize;
    let mut name_len = 0usize;
    let mut size = 0u64;
    let mut hash_len = 0usize;

    let status = unsafe {
        crate::fl_file_offer_read(
            bytes.as_ptr(),
            bytes.len(),
            tid_buf.as_mut_ptr(),
            tid_cap,
            &mut tid_len,
            name_buf.as_mut_ptr(),
            name_cap,
            &mut name_len,
            &mut size,
            hash_buf.as_mut_ptr(),
            hash_cap,
            &mut hash_len,
        )
    };
    if status != FL_OK {
        return status;
    }

    if env
        .set_byte_array_region(
            &out_transfer_id,
            0,
            &to_signed(&tid_buf[..tid_len.min(tid_cap)]),
        )
        .is_err()
        || env
            .set_int_array_region(&out_transfer_id_len, 0, &[tid_len as jint])
            .is_err()
        || env
            .set_byte_array_region(
                &out_file_name,
                0,
                &to_signed(&name_buf[..name_len.min(name_cap)]),
            )
            .is_err()
        || env
            .set_int_array_region(&out_file_name_len, 0, &[name_len as jint])
            .is_err()
        || env
            .set_long_array_region(&out_total_size, 0, &[size as jlong])
            .is_err()
        || env
            .set_byte_array_region(
                &out_total_hash,
                0,
                &to_signed(&hash_buf[..hash_len.min(hash_cap)]),
            )
            .is_err()
        || env
            .set_int_array_region(&out_total_hash_len, 0, &[hash_len as jint])
            .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }

    FL_OK
}

/// Собирает кадр `FileBlock`.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeFileBlockBuild<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    transfer_id: JByteArray<'local>,
    offset: jlong,
    data: JByteArray<'local>,
    out: JByteArray<'local>,
    out_len: JIntArray<'local>,
) -> jint {
    if out_len.is_null() {
        return crate::FL_ERR_INVALID_ARG;
    }
    let tid = match env.convert_byte_array(&transfer_id) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };
    let block_data = match env.convert_byte_array(&data) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };

    let mut мест = match env.get_array_length(&out) {
        Ok(v) => v as usize,
        Err(_) => return crate::FL_ERR_INTERNAL,
    };
    let mut буфер = vec![0u8; мест.max(1)];

    let status = unsafe {
        crate::fl_file_block_build(
            tid.as_ptr(),
            tid.len(),
            offset as u64,
            block_data.as_ptr(),
            block_data.len(),
            буфер.as_mut_ptr(),
            &mut мест,
        )
    };
    if status != FL_OK {
        return status;
    }

    let срез = буфер[..мест.min(буфер.len())].to_vec();
    if env
        .set_byte_array_region(&out, 0, &to_signed(&срез))
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }
    if env
        .set_int_array_region(&out_len, 0, &[мест as jint])
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }

    FL_OK
}

/// Разбирает тело `FileBlock`.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeFileBlockRead<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    body: JByteArray<'local>,
    out_transfer_id: JByteArray<'local>,
    out_transfer_id_len: JIntArray<'local>,
    out_offset: JLongArray<'local>,
    out_data: JByteArray<'local>,
    out_data_len: JIntArray<'local>,
) -> jint {
    if out_transfer_id_len.is_null() || out_offset.is_null() || out_data_len.is_null() {
        return crate::FL_ERR_INVALID_ARG;
    }
    let bytes = match env.convert_byte_array(&body) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };

    let tid_cap = match env.get_array_length(&out_transfer_id) {
        Ok(v) => v as usize,
        Err(_) => return crate::FL_ERR_INTERNAL,
    };
    let data_cap = match env.get_array_length(&out_data) {
        Ok(v) => v as usize,
        Err(_) => return crate::FL_ERR_INTERNAL,
    };

    let mut tid_buf = vec![0u8; tid_cap.max(1)];
    let mut data_buf = vec![0u8; data_cap.max(1)];
    let mut tid_len = 0usize;
    let mut offset = 0u64;
    let mut data_len = 0usize;

    let status = unsafe {
        crate::fl_file_block_read(
            bytes.as_ptr(),
            bytes.len(),
            tid_buf.as_mut_ptr(),
            tid_cap,
            &mut tid_len,
            &mut offset,
            data_buf.as_mut_ptr(),
            data_cap,
            &mut data_len,
        )
    };
    if status != FL_OK {
        return status;
    }

    if env
        .set_byte_array_region(
            &out_transfer_id,
            0,
            &to_signed(&tid_buf[..tid_len.min(tid_cap)]),
        )
        .is_err()
        || env
            .set_int_array_region(&out_transfer_id_len, 0, &[tid_len as jint])
            .is_err()
        || env
            .set_long_array_region(&out_offset, 0, &[offset as jlong])
            .is_err()
        || env
            .set_byte_array_region(
                &out_data,
                0,
                &to_signed(&data_buf[..data_len.min(data_cap)]),
            )
            .is_err()
        || env
            .set_int_array_region(&out_data_len, 0, &[data_len as jint])
            .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }

    FL_OK
}

/// Собирает кадр `FileRequest`.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeFileRequestBuild<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    transfer_id: JByteArray<'local>,
    missing_offsets: JLongArray<'local>,
    out_frame: JByteArray<'local>,
    out_len: JIntArray<'local>,
) -> jint {
    if out_len.is_null() {
        return crate::FL_ERR_INVALID_ARG;
    }
    let tid = match env.convert_byte_array(&transfer_id) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };
    let offsets_len = match env.get_array_length(&missing_offsets) {
        Ok(l) => l as usize,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };
    let mut offsets = vec![0i64; offsets_len];
    if offsets_len > 0 {
        if env
            .get_long_array_region(&missing_offsets, 0, &mut offsets)
            .is_err()
        {
            return crate::FL_ERR_INTERNAL;
        }
    }
    let offsets_u64: Vec<u64> = offsets.into_iter().map(|o| o as u64).collect();

    let out_cap = match env.get_array_length(&out_frame) {
        Ok(v) => v as usize,
        Err(_) => return crate::FL_ERR_INTERNAL,
    };
    let mut frame_buf = vec![0u8; out_cap.max(1)];
    let mut produced = 0usize;

    let status = unsafe {
        crate::fl_file_request_build(
            tid.as_ptr(),
            tid.len(),
            offsets_u64.as_ptr(),
            offsets_u64.len(),
            frame_buf.as_mut_ptr(),
            &mut produced,
        )
    };
    if status != FL_OK {
        return status;
    }

    if env
        .set_byte_array_region(
            &out_frame,
            0,
            &to_signed(&frame_buf[..produced.min(out_cap)]),
        )
        .is_err()
        || env
            .set_int_array_region(&out_len, 0, &[produced as jint])
            .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }

    FL_OK
}

/// Разбирает тело `FileRequest`.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeFileRequestRead<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    body: JByteArray<'local>,
    out_transfer_id: JByteArray<'local>,
    out_transfer_id_len: JIntArray<'local>,
    out_missing_offsets: JLongArray<'local>,
    out_missing_offsets_len: JIntArray<'local>,
) -> jint {
    if out_transfer_id_len.is_null() || out_missing_offsets_len.is_null() {
        return crate::FL_ERR_INVALID_ARG;
    }
    let bytes = match env.convert_byte_array(&body) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };

    let tid_cap = match env.get_array_length(&out_transfer_id) {
        Ok(v) => v as usize,
        Err(_) => return crate::FL_ERR_INTERNAL,
    };
    let offsets_cap = match env.get_array_length(&out_missing_offsets) {
        Ok(v) => v as usize,
        Err(_) => return crate::FL_ERR_INTERNAL,
    };

    let mut tid_buf = vec![0u8; tid_cap.max(1)];
    let mut offsets_buf = vec![0u64; offsets_cap.max(1)];
    let mut tid_len = 0usize;
    let mut offsets_len = 0usize;

    let status = unsafe {
        crate::fl_file_request_read(
            bytes.as_ptr(),
            bytes.len(),
            tid_buf.as_mut_ptr(),
            tid_cap,
            &mut tid_len,
            offsets_buf.as_mut_ptr(),
            offsets_cap,
            &mut offsets_len,
        )
    };
    if status != FL_OK {
        return status;
    }

    let offsets_i64: Vec<jlong> = offsets_buf[..offsets_len.min(offsets_cap)]
        .iter()
        .map(|&o| o as jlong)
        .collect();

    if env
        .set_byte_array_region(
            &out_transfer_id,
            0,
            &to_signed(&tid_buf[..tid_len.min(tid_cap)]),
        )
        .is_err()
        || env
            .set_int_array_region(&out_transfer_id_len, 0, &[tid_len as jint])
            .is_err()
        || env
            .set_long_array_region(&out_missing_offsets, 0, &offsets_i64)
            .is_err()
        || env
            .set_int_array_region(&out_missing_offsets_len, 0, &[offsets_len as jint])
            .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }

    FL_OK
}

/// Вычисляет хэш BLAKE3 (32 байта) от данных.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeBlake3Hash<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    data: JByteArray<'local>,
    out_hash: JByteArray<'local>,
) -> jint {
    let bytes = match env.convert_byte_array(&data) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };
    let cap = match env.get_array_length(&out_hash) {
        Ok(v) => v as usize,
        Err(_) => return crate::FL_ERR_INTERNAL,
    };
    if cap < 32 {
        return crate::FL_ERR_INVALID_ARG;
    }
    let mut hash = [0u8; 32];
    let status = unsafe { crate::fl_blake3_hash(bytes.as_ptr(), bytes.len(), hash.as_mut_ptr()) };
    if status != FL_OK {
        return status;
    }
    if env
        .set_byte_array_region(&out_hash, 0, &to_signed(&hash))
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }
    FL_OK
}

/// Создаёт инкрементальный вычислитель хэша BLAKE3.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeBlake3HasherCreate<
    'local,
>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    out_handle: JLongArray<'local>,
) -> jint {
    let mut handle = 0u64;
    let status = unsafe { crate::fl_blake3_hasher_create(&mut handle) };
    if status != FL_OK {
        return status;
    }
    if env
        .set_long_array_region(&out_handle, 0, &[handle as jlong])
        .is_err()
    {
        unsafe { crate::fl_blake3_hasher_free(handle) };
        return crate::FL_ERR_INTERNAL;
    }
    FL_OK
}

/// Добавляет порцию данных в инкрементальный вычислитель BLAKE3.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeBlake3HasherUpdate<
    'local,
>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    data: JByteArray<'local>,
) -> jint {
    let bytes = match env.convert_byte_array(&data) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };
    unsafe { crate::fl_blake3_hasher_update(handle as u64, bytes.as_ptr(), bytes.len()) }
}

/// Финализирует BLAKE3 хэш (32 байта).
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeBlake3HasherFinalize<
    'local,
>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    out_hash: JByteArray<'local>,
) -> jint {
    let cap = match env.get_array_length(&out_hash) {
        Ok(v) => v as usize,
        Err(_) => return crate::FL_ERR_INTERNAL,
    };
    if cap < 32 {
        return crate::FL_ERR_INVALID_ARG;
    }
    let mut hash = [0u8; 32];
    let status = unsafe { crate::fl_blake3_hasher_finalize(handle as u64, hash.as_mut_ptr()) };
    if status != FL_OK {
        return status;
    }
    if env
        .set_byte_array_region(&out_hash, 0, &to_signed(&hash))
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }
    FL_OK
}

/// Освобождает инкрементальный вычислитель BLAKE3.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeBlake3HasherFree<'local>(
    _env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
) -> jint {
    unsafe { crate::fl_blake3_hasher_free(handle as u64) }
}

/// Создаёт отправитель `FileSender` в Rust.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeFileSenderCreate<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    transfer_id: JByteArray<'local>,
    file_name: JString<'local>,
    total_size: jlong,
    total_hash: JByteArray<'local>,
    chunk_size: jint,
    out_handle: JLongArray<'local>,
) -> jint {
    if out_handle.is_null() {
        return crate::FL_ERR_INVALID_ARG;
    }
    let tid = match env.convert_byte_array(&transfer_id) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };
    let name: String = match env.get_string(&file_name) {
        Ok(s) => s.into(),
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };
    let hash = match env.convert_byte_array(&total_hash) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };
    let mut handle = 0u64;
    let status = unsafe {
        crate::fl_file_sender_create(
            tid.as_ptr(),
            tid.len(),
            name.as_ptr(),
            name.len(),
            total_size as u64,
            hash.as_ptr(),
            hash.len(),
            chunk_size as u32,
            &mut handle,
        )
    };
    if status != FL_OK {
        return status;
    }
    if env
        .set_long_array_region(&out_handle, 0, &[handle as jlong])
        .is_err()
    {
        unsafe { crate::fl_file_sender_free(handle) };
        return crate::FL_ERR_INTERNAL;
    }
    FL_OK
}

/// Возвращает следующий чанк для отправки из `FileSender`.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeFileSenderNextChunk<
    'local,
>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    out_offset: JLongArray<'local>,
    out_length: JIntArray<'local>,
    out_chunk_idx: JLongArray<'local>,
    out_is_done: JIntArray<'local>,
) -> jint {
    if out_offset.is_null()
        || out_length.is_null()
        || out_chunk_idx.is_null()
        || out_is_done.is_null()
    {
        return crate::FL_ERR_INVALID_ARG;
    }
    let mut offset = 0u64;
    let mut length = 0u32;
    let mut chunk_idx = 0usize;
    let mut is_done = 0u32;
    let status = unsafe {
        crate::fl_file_sender_next_chunk(
            handle as u64,
            &mut offset,
            &mut length,
            &mut chunk_idx,
            &mut is_done,
        )
    };
    if status != FL_OK {
        return status;
    }
    if env
        .set_long_array_region(&out_offset, 0, &[offset as jlong])
        .is_err()
        || env
            .set_int_array_region(&out_length, 0, &[length as jint])
            .is_err()
        || env
            .set_long_array_region(&out_chunk_idx, 0, &[chunk_idx as jlong])
            .is_err()
        || env
            .set_int_array_region(&out_is_done, 0, &[is_done as jint])
            .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }
    FL_OK
}

/// Собирает `FileBlock` кадр для указанного смещения и чанка.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeFileSenderBuildBlock<
    'local,
>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    offset: jlong,
    data: JByteArray<'local>,
    out_frame: JByteArray<'local>,
    out_len: JIntArray<'local>,
) -> jint {
    if out_len.is_null() {
        return crate::FL_ERR_INVALID_ARG;
    }
    let block_data = match env.convert_byte_array(&data) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };
    let cap = match env.get_array_length(&out_frame) {
        Ok(v) => v as usize,
        Err(_) => return crate::FL_ERR_INTERNAL,
    };
    let mut frame_buf = vec![0u8; cap.max(1)];
    let mut produced = 0usize;
    let status = unsafe {
        crate::fl_file_sender_build_block(
            handle as u64,
            offset as u64,
            block_data.as_ptr(),
            block_data.len(),
            frame_buf.as_mut_ptr(),
            &mut produced,
        )
    };
    if status != FL_OK {
        return status;
    }
    if env
        .set_byte_array_region(&out_frame, 0, &to_signed(&frame_buf[..produced.min(cap)]))
        .is_err()
        || env
            .set_int_array_region(&out_len, 0, &[produced as jint])
            .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }
    FL_OK
}

/// Передаёт полученный `FileRequest` в `FileSender` для повторной отправки утерянных блоков.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeFileSenderHandleRequest<
    'local,
>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    request_body: JByteArray<'local>,
    out_retransmit_count: JIntArray<'local>,
) -> jint {
    if out_retransmit_count.is_null() {
        return crate::FL_ERR_INVALID_ARG;
    }
    let req_bytes = match env.convert_byte_array(&request_body) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };
    let mut retransmit_count = 0usize;
    let status = unsafe {
        crate::fl_file_sender_handle_request(
            handle as u64,
            req_bytes.as_ptr(),
            req_bytes.len(),
            &mut retransmit_count,
        )
    };
    if status != FL_OK {
        return status;
    }
    if env
        .set_int_array_region(&out_retransmit_count, 0, &[retransmit_count as jint])
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }
    FL_OK
}

/// Освобождает объект `FileSender`.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeFileSenderFree<'local>(
    _env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
) -> jint {
    unsafe { crate::fl_file_sender_free(handle as u64) }
}

/// Создаёт получатель `FileReceiver` на основе тела `FileOffer`.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeFileReceiverCreate<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    offer_body: JByteArray<'local>,
    temp_path: JString<'local>,
    dest_path: JString<'local>,
    state_path: JString<'local>,
    chunk_size: jint,
    out_handle: JLongArray<'local>,
) -> jint {
    if out_handle.is_null() {
        return crate::FL_ERR_INVALID_ARG;
    }
    let body = match env.convert_byte_array(&offer_body) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };
    let temp_str: String = match env.get_string(&temp_path) {
        Ok(s) => s.into(),
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };
    let dest_str: String = match env.get_string(&dest_path) {
        Ok(s) => s.into(),
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };
    let state_str: Option<String> = if !state_path.is_null() {
        env.get_string(&state_path).ok().map(Into::into)
    } else {
        None
    };

    let mut handle = 0u64;
    let (sp_ptr, sp_len) = match &state_str {
        Some(s) => (s.as_ptr(), s.len()),
        None => (std::ptr::null(), 0),
    };

    let status = unsafe {
        crate::fl_file_receiver_create(
            body.as_ptr(),
            body.len(),
            temp_str.as_ptr(),
            temp_str.len(),
            dest_str.as_ptr(),
            dest_str.len(),
            sp_ptr,
            sp_len,
            chunk_size as u32,
            &mut handle,
        )
    };
    if status != FL_OK {
        return status;
    }
    if env
        .set_long_array_region(&out_handle, 0, &[handle as jlong])
        .is_err()
    {
        unsafe { crate::fl_file_receiver_free(handle) };
        return crate::FL_ERR_INTERNAL;
    }
    FL_OK
}

/// Принимает, валидирует по BLAKE3 и записывает блок файла `FileBlock`.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeFileReceiverWriteBlock<
    'local,
>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    block_body: JByteArray<'local>,
    out_chunk_idx: JLongArray<'local>,
    out_result: JIntArray<'local>,
) -> jint {
    if out_chunk_idx.is_null() || out_result.is_null() {
        return crate::FL_ERR_INVALID_ARG;
    }
    let body = match env.convert_byte_array(&block_body) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };
    let mut chunk_idx = 0usize;
    let mut result = 0u32;
    let status = unsafe {
        crate::fl_file_receiver_write_block(
            handle as u64,
            body.as_ptr(),
            body.len(),
            &mut chunk_idx,
            &mut result,
        )
    };
    if status != FL_OK {
        return status;
    }
    if env
        .set_long_array_region(&out_chunk_idx, 0, &[chunk_idx as jlong])
        .is_err()
        || env
            .set_int_array_region(&out_result, 0, &[result as jint])
            .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }
    FL_OK
}

/// Собирает кадр `FileRequest` со списком недостающих смещений блоков для докачки.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeFileReceiverBuildRequest<
    'local,
>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    out_frame: JByteArray<'local>,
    out_len: JIntArray<'local>,
) -> jint {
    if out_len.is_null() {
        return crate::FL_ERR_INVALID_ARG;
    }
    let cap = match env.get_array_length(&out_frame) {
        Ok(v) => v as usize,
        Err(_) => return crate::FL_ERR_INTERNAL,
    };
    let mut frame_buf = vec![0u8; cap.max(1)];
    let mut produced = cap;
    let status = unsafe {
        crate::fl_file_receiver_build_request(handle as u64, frame_buf.as_mut_ptr(), &mut produced)
    };
    let _ = env.set_int_array_region(&out_len, 0, &[produced as jint]);
    if status != FL_OK {
        return status;
    }
    if env
        .set_byte_array_region(&out_frame, 0, &to_signed(&frame_buf[..produced.min(cap)]))
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }
    FL_OK
}

/// Формирует порцию кадра FileRequest со списком недостающих блоков (батчирование).
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeFileReceiverBuildRequestBatch<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    start_chunk_idx: jlong,
    max_count: jint,
    out_frame: JByteArray<'local>,
    out_len: JIntArray<'local>,
    out_next_idx: JLongArray<'local>,
    out_is_last: JIntArray<'local>,
    out_missing_count: JIntArray<'local>,
) -> jint {
    if out_frame.is_null()
        || out_len.is_null()
        || out_next_idx.is_null()
        || out_is_last.is_null()
        || out_missing_count.is_null()
    {
        return crate::FL_ERR_INVALID_ARG;
    }
    let cap = match env.get_array_length(&out_frame) {
        Ok(v) => v as usize,
        Err(_) => return crate::FL_ERR_INTERNAL,
    };
    let mut frame_buf = vec![0u8; cap.max(1)];
    let mut produced = cap;
    let mut next_idx = 0usize;
    let mut is_last = 0u32;
    let mut missing_count = 0usize;
    let status = unsafe {
        crate::fl_file_receiver_build_request_batch(
            handle as u64,
            start_chunk_idx.max(0) as usize,
            max_count.max(0) as usize,
            frame_buf.as_mut_ptr(),
            &mut produced,
            &mut next_idx,
            &mut is_last,
            &mut missing_count,
        )
    };
    let _ = env.set_int_array_region(&out_len, 0, &[produced as jint]);
    let _ = env.set_long_array_region(&out_next_idx, 0, &[next_idx as jlong]);
    let _ = env.set_int_array_region(&out_is_last, 0, &[is_last as jint]);
    let _ = env.set_int_array_region(&out_missing_count, 0, &[missing_count as jint]);
    if status != FL_OK {
        return status;
    }
    if env
        .set_byte_array_region(&out_frame, 0, &to_signed(&frame_buf[..produced.min(cap)]))
        .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }
    FL_OK
}

/// Возвращает количество уже принятых блоков для получателя.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeFileReceiverReceivedChunks<
    'local,
>(
    _env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
) -> jlong {
    let mut count = 0usize;
    let status = unsafe { crate::fl_file_receiver_received_chunks(handle as u64, &mut count) };
    if status == crate::FL_OK {
        count as jlong
    } else {
        -1
    }
}

/// Финализирует приём: проверяет полный BLAKE3 хэш файла и перемещает его на постоянное место.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeFileReceiverFinish<
    'local,
>(
    _env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
) -> jint {
    unsafe { crate::fl_file_receiver_finish(handle as u64) }
}

/// Освобождает объект `FileReceiver`.
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeFileReceiverFree<'local>(
    _env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
) -> jint {
    unsafe { crate::fl_file_receiver_free(handle as u64) }
}

/// Собирает кадр `NotificationPost` (`KIND_NOTIFICATION_POST = 48`).
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeNotificationPostBuild<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    key: JString<'local>,
    pkg: JString<'local>,
    title: JString<'local>,
    body: JString<'local>,
    posted_ms: jlong,
    out: JByteArray<'local>,
    out_len: JIntArray<'local>,
) -> jint {
    if out.is_null() || out_len.is_null() {
        return crate::FL_ERR_INVALID_ARG;
    }
    let key_str: String = match env.get_string(&key) {
        Ok(s) => s.into(),
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };
    let pkg_str: String = match env.get_string(&pkg) {
        Ok(s) => s.into(),
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };
    let title_str: String = match env.get_string(&title) {
        Ok(s) => s.into(),
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };
    let body_str: String = match env.get_string(&body) {
        Ok(s) => s.into(),
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };

    let mut cap = match env.get_array_length(&out) {
        Ok(v) if v > 0 => v as usize,
        _ => return crate::FL_ERR_INVALID_ARG,
    };
    let mut buf = vec![0u8; cap];
    let status = unsafe {
        crate::fl_notification_post_build(
            key_str.as_ptr(),
            key_str.len(),
            pkg_str.as_ptr(),
            pkg_str.len(),
            title_str.as_ptr(),
            title_str.len(),
            body_str.as_ptr(),
            body_str.len(),
            posted_ms.max(0) as u64,
            buf.as_mut_ptr(),
            &mut cap,
        )
    };
    if status != FL_OK {
        return status;
    }
    if env
        .set_byte_array_region(&out, 0, &to_signed(&buf[..cap]))
        .is_err()
        || env
            .set_int_array_region(&out_len, 0, &[cap as jint])
            .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }
    FL_OK
}

/// Разбирает тело `NotificationPost` (`KIND_NOTIFICATION_POST = 48`).
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeNotificationPostRead<
    'local,
>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    body: JByteArray<'local>,
    out_key: JByteArray<'local>,
    out_key_len: JIntArray<'local>,
    out_pkg: JByteArray<'local>,
    out_pkg_len: JIntArray<'local>,
    out_title: JByteArray<'local>,
    out_title_len: JIntArray<'local>,
    out_body: JByteArray<'local>,
    out_body_len: JIntArray<'local>,
    out_posted_ms: JLongArray<'local>,
) -> jint {
    if out_key_len.is_null()
        || out_pkg_len.is_null()
        || out_title_len.is_null()
        || out_body_len.is_null()
        || out_posted_ms.is_null()
    {
        return crate::FL_ERR_INVALID_ARG;
    }
    let bytes = match env.convert_byte_array(&body) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };
    let key_cap = env.get_array_length(&out_key).unwrap_or(0).max(0) as usize;
    let pkg_cap = env.get_array_length(&out_pkg).unwrap_or(0).max(0) as usize;
    let title_cap = env.get_array_length(&out_title).unwrap_or(0).max(0) as usize;
    let body_cap = env.get_array_length(&out_body).unwrap_or(0).max(0) as usize;

    let mut key_buf = vec![0u8; key_cap.max(1)];
    let mut pkg_buf = vec![0u8; pkg_cap.max(1)];
    let mut title_buf = vec![0u8; title_cap.max(1)];
    let mut body_buf = vec![0u8; body_cap.max(1)];
    let mut key_len = 0usize;
    let mut pkg_len = 0usize;
    let mut title_len = 0usize;
    let mut body_len = 0usize;
    let mut posted_ms = 0u64;

    let status = unsafe {
        crate::fl_notification_post_read(
            bytes.as_ptr(),
            bytes.len(),
            key_buf.as_mut_ptr(),
            key_cap,
            &mut key_len,
            pkg_buf.as_mut_ptr(),
            pkg_cap,
            &mut pkg_len,
            title_buf.as_mut_ptr(),
            title_cap,
            &mut title_len,
            body_buf.as_mut_ptr(),
            body_cap,
            &mut body_len,
            &mut posted_ms,
        )
    };
    if status != FL_OK {
        return status;
    }

    if env
        .set_byte_array_region(&out_key, 0, &to_signed(&key_buf[..key_len.min(key_cap)]))
        .is_err()
        || env
            .set_int_array_region(&out_key_len, 0, &[key_len as jint])
            .is_err()
        || env
            .set_byte_array_region(&out_pkg, 0, &to_signed(&pkg_buf[..pkg_len.min(pkg_cap)]))
            .is_err()
        || env
            .set_int_array_region(&out_pkg_len, 0, &[pkg_len as jint])
            .is_err()
        || env
            .set_byte_array_region(
                &out_title,
                0,
                &to_signed(&title_buf[..title_len.min(title_cap)]),
            )
            .is_err()
        || env
            .set_int_array_region(&out_title_len, 0, &[title_len as jint])
            .is_err()
        || env
            .set_byte_array_region(
                &out_body,
                0,
                &to_signed(&body_buf[..body_len.min(body_cap)]),
            )
            .is_err()
        || env
            .set_int_array_region(&out_body_len, 0, &[body_len as jint])
            .is_err()
        || env
            .set_long_array_region(&out_posted_ms, 0, &[posted_ms as jlong])
            .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }
    FL_OK
}

/// Собирает кадр `NotificationDismiss` (`KIND_NOTIFICATION_DISMISS = 49`).
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeNotificationDismissBuild<
    'local,
>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    key: JString<'local>,
    out: JByteArray<'local>,
    out_len: JIntArray<'local>,
) -> jint {
    if out.is_null() || out_len.is_null() {
        return crate::FL_ERR_INVALID_ARG;
    }
    let key_str: String = match env.get_string(&key) {
        Ok(s) => s.into(),
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };
    let mut cap = match env.get_array_length(&out) {
        Ok(v) if v > 0 => v as usize,
        _ => return crate::FL_ERR_INVALID_ARG,
    };
    let mut buf = vec![0u8; cap];
    let status = unsafe {
        crate::fl_notification_dismiss_build(
            key_str.as_ptr(),
            key_str.len(),
            buf.as_mut_ptr(),
            &mut cap,
        )
    };
    if status != FL_OK {
        return status;
    }
    if env
        .set_byte_array_region(&out, 0, &to_signed(&buf[..cap]))
        .is_err()
        || env
            .set_int_array_region(&out_len, 0, &[cap as jint])
            .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }
    FL_OK
}

/// Разбирает тело `NotificationDismiss` (`KIND_NOTIFICATION_DISMISS = 49`).
#[no_mangle]
pub extern "system" fn Java_com_naua_1braidwork_app_BraidworkCore_nativeNotificationDismissRead<
    'local,
>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    body: JByteArray<'local>,
    out_key: JByteArray<'local>,
    out_key_len: JIntArray<'local>,
) -> jint {
    if out_key_len.is_null() {
        return crate::FL_ERR_INVALID_ARG;
    }
    let bytes = match env.convert_byte_array(&body) {
        Ok(v) => v,
        Err(_) => return crate::FL_ERR_INVALID_ARG,
    };
    let key_cap = env.get_array_length(&out_key).unwrap_or(0).max(0) as usize;
    let mut key_buf = vec![0u8; key_cap.max(1)];
    let mut key_len = 0usize;
    let status = unsafe {
        crate::fl_notification_dismiss_read(
            bytes.as_ptr(),
            bytes.len(),
            key_buf.as_mut_ptr(),
            key_cap,
            &mut key_len,
        )
    };
    if status != FL_OK {
        return status;
    }
    if env
        .set_byte_array_region(&out_key, 0, &to_signed(&key_buf[..key_len.min(key_cap)]))
        .is_err()
        || env
            .set_int_array_region(&out_key_len, 0, &[key_len as jint])
            .is_err()
    {
        return crate::FL_ERR_INTERNAL;
    }
    FL_OK
}
