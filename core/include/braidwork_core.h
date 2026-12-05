/*
 * Braidwork — граница C ABI.
 *
 * Файл статичен и проверяется в CI сравнением с перегенерированным (D-010).
 * Правки вносятся руками: это публичный контракт, и его должны ревьюить глазами,
 * а не генерировать из исходников Rust.
 *
 * Правила, которые клиент обязан соблюдать:
 *   - все строки UTF-8 и всегда с явной длиной;
 *   - память из ядра освобождается только через fl_free, ровно один раз;
 *   - хэндл непрозрачен, его внутреннее значение трогать нельзя;
 *   - при FL_ERR_PANIC сессия считается потерянной и пересоздаётся;
 *   - для функций с out_data и out_len: на входе *out_len передаёт ёмкость
 *     выделенного буфера (если > 0). Если буфер мал, возвращается FL_ERR_INVALID_ARG
 *     и в *out_len записывается требуемый размер. Если out_data == NULL,
 *     функция возвращает FL_OK и записывает в *out_len требуемый размер буфера.
 */

#ifndef BRAIDWORK_CORE_H
#define BRAIDWORK_CORE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Версия ABI. Клиент обязан отказаться работать при несовпадении. */
#define FL_ABI_VERSION 1u

/* Количество байт, которое занимает device_id. */
#define FL_DEVICE_ID_MAX 32u

/* Буфер под отпечаток ключа: 16 символов и три пробела. */
#define FL_FINGERPRINT_MAX 32u

/* Результат операции. */
typedef int32_t fl_status;

#define FL_OK                  0
#define FL_ERR_INVALID_ARG     1
#define FL_ERR_NO_MEMORY       2
#define FL_ERR_CRYPTO          3
#define FL_ERR_NOT_TRUSTED     4
#define FL_ERR_ALREADY_EXISTS  5
#define FL_ERR_TRANSPORT       6
#define FL_ERR_INTERNAL        7
/* Ловушка сработала: состояние потеряно, объект нужно пересоздать. */
#define FL_ERR_PANIC           8
/*
 * Хранилище ключей нечитаемо: файл повреждён, обрезан или записан другой версией
 * ядра. Клиент обязан показать это пользователю и НЕ заменять ключи: новая пара
 * ключей означала бы, что все ранее доверенные устройства стали чужими.
 */
#define FL_ERR_STORAGE         9

/* Размер буфера публичных ключей, который заполняют функции хранилища. */
#define FL_PUBLIC_KEYS_LEN 96u

/* Событие для колбэка клиента. Значения стабильны, новые только добавляются. */
typedef enum {
    FL_EVENT_NONE          = 0,
    FL_EVENT_DEVICE_FOUND  = 1,
    FL_EVENT_DEVICE_LOST   = 2,
    FL_EVENT_READY         = 3,
    FL_EVENT_CLIPBOARD     = 4,
    FL_EVENT_NOTIFICATION  = 5,
    FL_EVENT_SCREEN_FRAME  = 6
} fl_event_type;

/*
 * Колбэк клиента. Вызывается из потока ядра, не из UI-потока клиента:
 * передача в UI обязана быть собственной работой клиента.
 *
 * Возвращаемое значение игнорируется: клиент не может отменить событие.
 */
typedef void (*fl_callback)(void *context, fl_event_type event, const uint8_t *data, size_t len);

/*
 * Длина файла ключей. Клиент вызывает до выделения буфера: значение фиксировано
 * и не зависит от версии, поэтому достаточно одного вызова за жизнь процесса.
 */
size_t fl_keys_blob_len(void);

/*
 * Сессия между двумя устройствами.
 *
 * Сессия живёт дольше одного вызова, поэтому клиенту нужен хэндл. Хэндл
 * проверяется на каждом вызове: клиент держит его в своих переменных и вполне
 * может отдать освобождённый — это даёт FL_ERR_INVALID_ARG, а не чужой объект.
 *
 * Рукопожатие Noise XX — это три сообщения, а не два:
 *   инициатор -> e
 *   ответчик  <- e, ee
 *   инициатор -> s, se
 * Ответчик после чтения сразу пишет своё, отдельного шага «прочитал» нет.
 *
 * Важно о безопасности: рукопожатие само по себе НЕ определяет, кто перед нами.
 * Первое сообщение несёт только эфемерный ключ, поэтому ответчик принимает его
 * от любого, кто подключился. Личность связывается на третьем сообщении, а
 * сверяется подписью Hello поверх уже установленного канала. Отсюда правило:
 * fl_hello_verify зовётся на КАЖДОМ соединении, а не только при первом
 * сопряжении.
 */

/* Создаёт сессию по сохранённым ключам устройства. */
fl_status fl_session_create(const uint8_t *blob, size_t blob_len,
                            uint32_t role, uint64_t *out_handle);

/*
 * Один шаг рукопожатия.
 *
 * Пустой input означает «говори сам», непустой — «продолжай после полученного».
 * В out_step кладётся FL_STEP_SEND, FL_STEP_WAIT или FL_STEP_COMPLETE.
 *
 * out_data вместе с out_len: когда отправлять нечего, out_len равен нулю и
 * out_data можно передать NULL. Чтобы узнать нужный размер, зови с out_data =
 * NULL — вернётся длина и FL_ERR_INVALID_ARG, если длина ненулевая.
 */
fl_status fl_session_step(uint64_t handle,
                          const uint8_t *input, size_t input_len,
                          size_t *out_step,
                          uint8_t *out_data, size_t *out_len);

/* Готова ли сессия к обмену: 1 — да, 0 — ещё рукопожатие. */
fl_status fl_session_ready(uint64_t handle, uint32_t *out_ready);

/*
 * Переводит сессию из рукопожатия в обмен.
 *
 * Переход явный и ровно один раз. До него fl_session_seal и fl_session_open
 * возвращают FL_ERR_CRYPTO, а повторный вызов — тоже: состояние ушло внутрь
 * snow, второй раз брать нечего.
 */
fl_status fl_session_finish(uint64_t handle);

/* Шифрует и расшифровывает сообщение. */
fl_status fl_session_seal(uint64_t handle,
                          const uint8_t *payload, size_t payload_len,
                          uint8_t *out_frame, size_t *out_len);
fl_status fl_session_open(uint64_t handle,
                          const uint8_t *frame, size_t frame_len,
                          uint8_t *out_payload, size_t *out_len);

/*
 * Освобождает сессию.
 *
 * Повторный вызов с тем же хэндл даёт FL_ERR_INVALID_ARG, а не паникует: клиент
 * вправе освободить объект в обработчике ошибки, не зная, что он уже освобождён.
 */
fl_status fl_session_free(uint64_t handle);

/*
 * Собирает Hello устройства.
 *
 * Отдельная функция, а не часть создания сессии: Hello ходит по открытому
 * каналу обнаружения и должен быть готов до того, как напарник подключился.
 * Имя приходит UTF-8 длиной name_len.
 */
fl_status fl_hello_build(const uint8_t *blob, size_t blob_len,
                         const uint8_t *display_name, size_t name_len,
                         uint64_t nonce, uint64_t unix_time_ms,
                         uint8_t *out_data, size_t *out_len);

/*
 * Разбирает и проверяет Hello полученного устройства.
 *
 * Проверяется и подпись, и соответствие ключу из файла: устройство подписало бы
 * чужим ключом и прошло верификацию, если бы сверялась только подпись.
 *
 * Идентификатор и имя возвращаются готовыми, чтобы клиенту не пришлось заводить
 * второго разборщика протокола — а он разошёлся бы с первым.
 */
fl_status fl_hello_verify(const uint8_t *expected_blob, size_t expected_blob_len,
                          const uint8_t *body, size_t body_len,
                          uint8_t *out_id, size_t *out_id_len,
                          uint8_t *out_name, size_t *out_name_len);

/*
 * Создаёт новый набор ключей и отдаёт его для сохранения.
 *
 * Вызывается РОВНО ОДИН раз за жизнь устройства. При следующем запуске клиент
 * обязан загрузить сохранённые байты через fl_keys_load. Второй вызов на том же
 * устройстве создаст другое устройство с другим device_id, и всё накопленное
 * доверие перестанет существовать.
 *
 * Ядро не пишет файлы само: хранилище у Android, Windows и Linux устроено
 * по-разному. Клиент кладёт байты в приватное место приложения.
 *
 * out_blob получает fl_keys_blob_len() байт, out_public — FL_PUBLIC_KEYS_LEN.
 * Одноразовый ключ qr в файл не входит и выдаётся отдельно при сопряжении.
 */
fl_status fl_keys_create(uint8_t *out_blob, uint8_t *out_public);

/*
 * Загружает ключи из сохранённого файла и отдаёт публичные ключи.
 *
 * Возвращает FL_ERR_STORAGE, если файл повреждён, обрезан, записан другой
 * версией ядра или имеет чужое начало файла. Клиент обязан сообщить об этом
 * пользователю и не создавать новые ключи молча.
 *
 * out_public получает FL_PUBLIC_KEYS_LEN байт: signing (32), static (32),
 * qr (32, нули если ключ уже использован).
 */
fl_status fl_keys_load(const uint8_t *blob, size_t blob_len, uint8_t *out_public);

/*
 * Идентификатор устройства из сохранённого файла ключей.
 *
 * Приватные ключи не восстанавливаются и наружу не отдаются: вычисляется только
 * публичный signing-ключ. Нужен там, где ключи в памяти держать незачем, —
 * например для сверки по QR при сопряжении.
 */
/* Отпечаток ключа подписи этого устройства: "ABCD EFGH IJKL MNOP".
 * Нужен клиенту, чтобы показать человеку СВОЙ отпечаток для сверки с отпечатком
 * соседа. Считать его на стороне клиента нельзя: вторая реализация разъедется с
 * ядром при первом же изменении формата, и сверка станет всегда «не совпало».
 * out_fp — не менее FL_FINGERPRINT_MAX байт. Возвращает длину в out_len. */
fl_status fl_keys_fingerprint(const uint8_t *blob, size_t blob_len,
                              uint8_t *out_fp, size_t *out_len);

/* Буфер под кадр Heartbeat и предел содержимого буфера обмена. Обязаны
 * совпадать с HEARTBEAT_FRAME_MAX и CLIPBOARD_MAX в ядре: расхождение не даёт
 * ошибки сборки, а тихо обрезанный кадр или текст. */
#define FL_HEARTBEAT_FRAME_MAX 256u
#define FL_CLIPBOARD_MAX 65536u
#define FL_NOTIFICATION_FRAME_MAX 16384u
#define FL_FILE_BLOCK_MAX (256u * 1024u)
#define FL_FILE_BLOCK_FRAME_MAX (FL_FILE_BLOCK_MAX + 1024u)
#define FL_FILE_OFFER_FRAME_MAX 4096u
#define FL_FILE_REQUEST_FRAME_MAX (16u * 1024u)
#define FL_HASH_LEN 32u

/* Собирает кадр Heartbeat — первое, что уходит по установленному каналу.
 * Несёт настоящие значения: время, заряд, зарядку. measured_kbps остаётся
 * нулём и означает «не измерено», а не «нулевая скорость»: подставлять
 * правдоподобное число, измеренное не тем методом, нельзя.
 *
 * Заряд выше 100 отвергается, а не обрезается.
 * out_data — не менее FL_HEARTBEAT_FRAME_MAX байт. Длина кадра в out_len. */
fl_status fl_heartbeat_build(uint64_t unix_time_ms, uint32_t battery_percent,
                              uint8_t charging, uint8_t *out_data, size_t *out_len);

/* Разбирает тело Heartbeat в значения для показа. Возвращает ровно то, что
 * прислал напарник, без округлений и подстановок: человек сверяет эти числа
 * со своим экраном. charging — 0 или 1. */
fl_status fl_heartbeat_read(const uint8_t *body, size_t body_len,
                             uint64_t *out_unix_ms, uint32_t *out_battery,
                             uint32_t *out_charging);

/* Собирает кадр ClipboardContent. Хэш содержимого считает ядро: клиент его не
 * передаёт, потому что посчитанный на стороне приложения хэш нечем сверить, а
 * молчащее несовпадение хэшей хуже их отсутствия.
 *
 * Содержимое обязано быть UTF-8 и не длиннее FL_CLIPBOARD_MAX: иначе клиент
 * показал бы человеку «�» посреди текста, который тот собирается прочитать.
 * Больше предела отвергается, а не режется наполовину.
 * out_data — не менее FL_CLIPBOARD_MAX байт. Длина кадра в out_len. */
fl_status fl_clipboard_build(const uint8_t *content, size_t content_len,
                             const uint8_t *mime_type, size_t mime_len,
                             uint8_t *out_data, size_t *out_len);

/* Разбирает тело ClipboardContent в содержимое и тип.
 *
 * Нулевая ёмкость при пустом указателе означает «узнай размер»: длины
 * заполняются, содержимое не копируется. Ненулевая, но недостаточная ёмкость —
 * ошибка вызывающего, молча обрезать нельзя: человек получил бы половину
 * пароля и счёл бы его неверным. */
fl_status fl_clipboard_read(const uint8_t *body, size_t body_len,
                            uint8_t *out_content, size_t content_cap, size_t *out_content_len,
                            uint8_t *out_mime, size_t mime_cap, size_t *out_mime_len);

/* Собирает кадр NotificationPost (KIND_NOTIFICATION_POST = 48). */
fl_status fl_notification_post_build(const uint8_t *android_key, size_t android_key_len,
                                     const uint8_t *package_name, size_t package_name_len,
                                     const uint8_t *title, size_t title_len,
                                     const uint8_t *body, size_t body_len,
                                     uint64_t posted_ms,
                                     uint8_t *out_data, size_t *out_len);

/* Разбирает тело NotificationPost в ключ, пакет, заголовок, текст и время. */
fl_status fl_notification_post_read(const uint8_t *body, size_t body_len,
                                    uint8_t *out_key, size_t key_cap, size_t *out_key_len,
                                    uint8_t *out_pkg, size_t pkg_cap, size_t *out_pkg_len,
                                    uint8_t *out_title, size_t title_cap, size_t *out_title_len,
                                    uint8_t *out_body, size_t body_cap, size_t *out_body_len,
                                    uint64_t *out_posted_ms);

/* Собирает кадр NotificationDismiss (KIND_NOTIFICATION_DISMISS = 49). */
fl_status fl_notification_dismiss_build(const uint8_t *android_key, size_t android_key_len,
                                        uint8_t *out_data, size_t *out_len);

/* Разбирает тело NotificationDismiss в ключ уведомления. */
fl_status fl_notification_dismiss_read(const uint8_t *body, size_t body_len,
                                       uint8_t *out_key, size_t key_cap, size_t *out_key_len);

/* Вычисляет хэш BLAKE3 (32 байта) от переданных данных data_len. */
fl_status fl_blake3_hash(const uint8_t *data, size_t data_len, uint8_t *out_hash);

/* Поточный инкрементальный расчёт хэша BLAKE3 для больших файлов без расхода памяти. */
fl_status fl_blake3_hasher_create(uint64_t *out_handle);
fl_status fl_blake3_hasher_update(uint64_t handle, const uint8_t *data, size_t data_len);
fl_status fl_blake3_hasher_finalize(uint64_t handle, uint8_t *out_hash);
fl_status fl_blake3_hasher_free(uint64_t handle);

/* Собирает кадр FileOffer (предложение передачи файла).
 * transfer_id — до 64 байт идентификатора передачи.
 * file_name — UTF-8 имя файла (без путей), длины file_name_len.
 * total_size — общий размер файла в байтах.
 * total_hash — 32 байта хэша BLAKE3 всего файла.
 * out_data — не менее FL_FILE_OFFER_FRAME_MAX байт. Длина кадра в out_len. */
fl_status fl_file_offer_build(const uint8_t *transfer_id, size_t transfer_id_len,
                             const uint8_t *file_name, size_t file_name_len,
                             uint64_t total_size,
                             const uint8_t *total_hash, size_t total_hash_len,
                             uint8_t *out_data, size_t *out_len);

/* Разбирает тело FileOffer. */
fl_status fl_file_offer_read(const uint8_t *body, size_t body_len,
                            uint8_t *out_transfer_id, size_t transfer_id_cap, size_t *out_transfer_id_len,
                            uint8_t *out_file_name, size_t file_name_cap, size_t *out_file_name_len,
                            uint64_t *out_total_size,
                            uint8_t *out_total_hash, size_t total_hash_cap, size_t *out_total_hash_len);

/* Собирает кадр FileBlock (блок файла с автоматическим подсчётом BLAKE3-хэша блока).
 * data — данные блока размером data_len (до FL_FILE_BLOCK_MAX).
 * out_data — не менее FL_FILE_BLOCK_FRAME_MAX байт. Длина кадра в out_len. */
fl_status fl_file_block_build(const uint8_t *transfer_id, size_t transfer_id_len,
                             uint64_t offset,
                             const uint8_t *data, size_t data_len,
                             uint8_t *out_data, size_t *out_len);

/* Разбирает тело FileBlock.
 * Проверяет целостность: вычисляет BLAKE3 от принятых данных и сравнивает с block_hash.
 * При несовпадении возвращает FL_ERR_CRYPTO. */
fl_status fl_file_block_read(const uint8_t *body, size_t body_len,
                            uint8_t *out_transfer_id, size_t transfer_id_cap, size_t *out_transfer_id_len,
                            uint64_t *out_offset,
                            uint8_t *out_data, size_t data_cap, size_t *out_data_len);

/* Собирает кадр FileRequest (запрос недостающих смещений при докачке).
 * missing_offsets — массив смещений недостающих блоков длины missing_offsets_len.
 * out_data — не менее FL_FILE_REQUEST_FRAME_MAX байт. Длина кадра в out_len. */
fl_status fl_file_request_build(const uint8_t *transfer_id, size_t transfer_id_len,
                               const uint64_t *missing_offsets, size_t missing_offsets_len,
                               uint8_t *out_data, size_t *out_len);

/* Разбирает тело FileRequest. */
fl_status fl_file_request_read(const uint8_t *body, size_t body_len,
                              uint8_t *out_transfer_id, size_t transfer_id_cap, size_t *out_transfer_id_len,
                              uint64_t *out_missing_offsets, size_t missing_offsets_cap, size_t *out_missing_offsets_len);

/* Создаёт объект FileSender для управления отправкой файла. */
fl_status fl_file_sender_create(const uint8_t *transfer_id, size_t transfer_id_len,
                               const uint8_t *file_name, size_t file_name_len,
                               uint64_t total_size,
                               const uint8_t *total_hash, size_t total_hash_len,
                               uint32_t chunk_size, uint64_t *out_handle);

/* Возвращает параметры следующего блока для отправки. */
fl_status fl_file_sender_next_chunk(uint64_t handle, uint64_t *out_offset,
                                   uint32_t *out_length, size_t *out_chunk_idx,
                                   uint32_t *out_is_done);

/* Собирает FileBlock кадр из предоставленных байтов блока. */
fl_status fl_file_sender_build_block(uint64_t handle, uint64_t offset,
                                    const uint8_t *data, size_t data_len,
                                    uint8_t *out_data, size_t *out_len);

/* Передаёт FileRequest в FileSender для повторной отправки запрошенных блоков. */
fl_status fl_file_sender_handle_request(uint64_t handle, const uint8_t *request_body,
                                       size_t request_body_len, size_t *out_retransmit_count);

/* Освобождает объект FileSender. */
fl_status fl_file_sender_free(uint64_t handle);

/* Создаёт объект FileReceiver на основе предложения FileOffer (с поддержкой Resume через state_path). */
fl_status fl_file_receiver_create(const uint8_t *offer_body, size_t offer_body_len,
                                 const uint8_t *temp_path, size_t temp_path_len,
                                 const uint8_t *dest_path, size_t dest_path_len,
                                 const uint8_t *state_path, size_t state_path_len,
                                 uint32_t chunk_size, uint64_t *out_handle);

/* Записывает и проверяет принятый FileBlock. */
fl_status fl_file_receiver_write_block(uint64_t handle, const uint8_t *block_body,
                                      size_t block_body_len, size_t *out_chunk_idx,
                                      uint32_t *out_result);

/* Формирует кадр FileRequest со списком недостающих блоков (порция до 1024 смещений). */
fl_status fl_file_receiver_build_request(uint64_t handle, uint8_t *out_data, size_t *out_len);

/* Формирует порцию кадра FileRequest со списком недостающих блоков для докачки (батчирование для лимита Noise 64 КиБ).
 * start_chunk_idx: абсолютный индекс первого проверяемого чанка (0..total_chunks).
 * max_count: максимальное число смещений в порции (ограничено MAX_REQUEST_OFFSETS_PER_FRAME = 1024).
 * out_next_chunk_idx: следующий абсолютный индекс чанка для очередного вызова.
 * out_is_last: 1, если все недостающие блоки уже запрошены.
 * out_missing_count: количество смещений недостающих блоков, упакованных в кадр. */
fl_status fl_file_receiver_build_request_batch(uint64_t handle, size_t start_chunk_idx,
                                              size_t max_count, uint8_t *out_data,
                                              size_t *out_len, size_t *out_next_chunk_idx,
                                              uint32_t *out_is_last, size_t *out_missing_count);

/* Возвращает количество уже принятых блоков для получателя (полезно для обнаружения и ведения Resume). */
fl_status fl_file_receiver_received_chunks(uint64_t handle, size_t *out_count);

/* Финализирует приём: проверяет BLAKE3 и переименовывает файл в целевую директорию. */
fl_status fl_file_receiver_finish(uint64_t handle);

/* Освобождает объект FileReceiver. */
fl_status fl_file_receiver_free(uint64_t handle);

fl_status fl_keys_device_id(const uint8_t *blob, size_t blob_len,
                            uint8_t *out_id, size_t *out_len);

/*
 * Генерирует ключи устройства.
 *
 * Устаревшая функция, оставлена ради совместимости с уже выпущенными клиентами.
 * Ключи из неё нигде не сохраняются, поэтому повторный вызов даёт новое
 * устройство. Новым клиентам использовать fl_keys_create и fl_keys_load.
 */
fl_status fl_init(uint8_t *out_public, size_t *out_len);

/*
 * Вычисляет device_id из публичного signing-ключа.
 *
 * out_id должен быть не меньше FL_DEVICE_ID_MAX байт. Длина пишется в out_len.
 * Нужен клиенту, чтобы показать идентификатор для сверки при сопряжении.
 */
fl_status fl_device_id(const uint8_t *signing_public, uint8_t *out_id, size_t *out_len);

/*
 * Проверяет подпись рукопожатия.
 *
 * Возвращает FL_OK либо FL_ERR_NOT_TRUSTED. Клиент обязан вызывать её на каждом
 * установлении соединения, а не только при первом сопряжении: объявление себя
 * чужим устройством в сети подделывается тривиально.
 */
fl_status fl_verify_signature(const uint8_t *signing_public,
                              const uint8_t *tape, size_t tape_len,
                              const uint8_t *signature);

/* =============================================================================
 * Кадрирование
 *
 * Тела сообщений — protobuf, а заголовок пакета написан руками: его читают до
 * разбора тела, чтобы незнакомый тип отбросить дёшево. Формат задан в
 * PROTOCOL.md, раздел 4.
 * ========================================================================== */

/*
 * Собирает кадр из готового protobuf-тела.
 *
 * Клиенту нужен именно кадр, а не тело: тип сообщения объявляется в заголовке,
 * и на провод уходит он вместе с телом. Собирать кадр в клиенте нельзя — второй
 * разборщик рано или поздно разошёлся бы с ядром.
 *
 * Как и в fl_session_step: out_frame = NULL спрашивает нужную длину, и тогда
 * возвращается FL_ERR_INVALID_ARG, если длина ненулевая. Так клиенту не нужно
 * выделять 4 МиБ на каждый кадр.
 */
fl_status fl_frame_encode(uint32_t kind, uint16_t flags,
                          const uint8_t *body, size_t body_len,
                          uint8_t *out_frame, size_t *out_len);

/* Максимальная длина тела кадра, байт. */
#define FL_FRAME_MAX_BODY 4194304u

/* Начало пакета: «BW». Стоит первым, чтобы отличить наш трафик от чужого. */
#define FL_FRAME_MAGIC_0 0x42u
#define FL_FRAME_MAGIC_1 0x57u

/* =============================================================================
 * Транспорт
 *
 * Пять каналов скрыты за одним интерфейсом: клиент не должен знать, по какому
 * каналу идёт трафик. Сейчас реализован LAN.
 *
 * Наружу отдаётся ровно то, что нужно: хэндл транспорта, неблокирующий опрос
 * событий и отправка готового кадра. Никаких футур и колбэков — см. правила
 * границы вверху файла.
 * ========================================================================== */

/* Типы событий транспорта. */
#define FL_EV_STATE      0u /* состояние изменилось, см. fl_transport_state */
#define FL_EV_DISCOVERED 1u /* найдено устройство в сети */
#define FL_EV_INCOMING   2u /* входящее соединение, рукопожатие начато */
#define FL_EV_CONNECTED  3u /* соединение открыто нами */
#define FL_EV_FRAME      4u /* пришёл кадр в расшифрованном виде */
#define FL_EV_CLOSED     5u /* соединение закрыто */
#define FL_EV_NOTICE     6u /* нефатальная ошибка, транспорт продолжает работу */

/* Состояния транспорта для FL_EV_STATE. */
#define FL_STATE_IDLE        0u
#define FL_STATE_ANNOUNCING  1u /* идёт объявление о себе */
#define FL_STATE_READY       2u
#define FL_STATE_STOPPING    3u
#define FL_STATE_FAILED      4u

/*
 * Событие транспорта.
 *
 * Порядок и размер полей — часть контракта: клиент размещает структуру у себя.
 * Любая перестановка или вставка в середину сломает его молча, без ошибки
 * сборки. Поэтому дополнение возможно только в конце структуры.
 *
 * Тела кадров разной длины, а структура фиксированная, поэтому тело лежит не в
 * структуре, а в отдельном буфере: событие несёт СМЕЩЕНИЕ своего тела, а не
 * указатель. Указатель в чужой памяти клиенту бесполезен.
 */
typedef struct fl_trans_event {
  uint32_t event_type;   /* одно из FL_EV_* */
  uint32_t kind;         /* тип сообщения для FL_EV_FRAME */
  uint16_t flags;        /* флаги кадра для FL_EV_FRAME */
  uint16_t state;        /* состояние транспорта для FL_EV_STATE */
  uint64_t conn;         /* хэндл соединения, 0 там, где соединения нет */
  uint32_t payload_len;  /* длина тела в буфере ответов */
  uint32_t payload_off;  /* смещение тела от начала буфера ответов */
  uint32_t device_id[8]; /* до FL_DEVICE_ID_MAX байт, FL_EV_DISCOVERED; остальное нули */
  uint16_t port;         /* порт напарника для FL_EV_DISCOVERED */
  int32_t  error;        /* код ошибки для FL_EV_NOTICE */
  /* Адрес напарника для FL_EV_DISCOVERED, четыре байта в сетевом порядке. */
  uint8_t  ipv4[4];
} fl_trans_event;

/*
 * Поднимает канал локальной сети.
 *
 * Ключи берутся из файла устройства, а не создаются здесь: транспорт обязан
 * работать от настоящей личности, иначе напарник не сверит подпись, а
 * идентификатор устройства будет меняться при каждом запуске.
 *
 * display_name — UTF-8 длиной name_len. Может быть пустым: устройство ещё не
 * названо, и это не повод отказывать в канале.
 *
 * port = 0 означает «выбери свободный». Настоящий порт клиент узнаёт через
 * fl_transport_port и показывает пользователю — по нему вводится адрес вручную,
 * когда широковещание запрещено сетью.
 *
 * Возвращает FL_ERR_STORAGE, если файл ключей не читается. Клиент обязан
 * сообщить об этом пользователю, а не создать новые ключи молча.
 */
fl_status fl_transport_lan_start(const uint8_t *blob, size_t blob_len,
                                 const uint8_t *display_name, size_t name_len,
                                 /* NULL или пусто: клиент о системе не знает.
                                  * Объявление отправится без платформы, и строка
                                  * на карточке останется пустой — честнее, чем
                                  * подставлять «неизвестно» от ядра. */
                                 const uint8_t *platform, size_t platform_len,
                                 /* Тип устройства: "phone", "tablet" или "laptop".
                                  * Объявляет отправитель: получатель знает только
                                  * адрес и четыре байта порта из пакета, и по ним
                                  * тип соседа не восстанавливается.
                                  *
                                  * NULL или пусто — обычное состояние (клиент не
                                  * смог определить тип, либо напарник старый и поля
                                  * в объявлении не было). На карточке у соседа в
                                  * этом случае будет «неизвестно»; подставлять
                                  * ноутбук по умолчанию нельзя. */
                                 const uint8_t *device_kind, size_t device_kind_len,
                                 uint16_t port,
                                 uint64_t *out_handle);

/*
 * Забирает накопившиеся события одним вызовом.
 *
 * События не висят в глобальной очереди и не забираются отдельным вызовом:
 * второй способ забрать то же самое всегда возвращает пусто, и проверка по
 * событиям проходит, ничего не проверяя.
 *
 * Тела пишутся подряд в out_payloads, а каждое событие несёт смещение своего
 * тела. Если тело не влезло в буфер, событие пропускается целиком, а не
 * половиной: половина тела хуже, чем ничего — клиент не отличил бы обрыв от
 * короткого сообщения.
 *
 * Ноль событий при FL_OK — это «жди дальше», а не ошибка. Клиент зовёт функцию в
 * цикле, и отсутствие событий должно быть обычным ответом.
 *
 * out_events может быть NULL, если клиенту сейчас не нужны события: тогда
 * max_events тоже игнорируется, а тела всё равно пишутся.
 */
fl_status fl_transport_poll(uint64_t handle,
                            fl_trans_event *out_events, size_t max_events,
                            uint8_t *out_payloads, size_t payloads_cap,
                            size_t *out_count, size_t *out_used);

/*
 * Подключается к устройству по адресу.
 *
 * ip4 — четыре байта адреса в сетевем порядке, как пришли в событии
 * FL_EV_DISCOVERED. Строкой адрес не берётся намеренно: разбор строки на
 * стороне C дал бы клиенту лишний код и лишний источник расхождений с тем, что
 * уже напечатано в настройках.
 *
 * Адрес обязателен и должен прийти из объявления: порт у всех устройств один,
 * и без адреса подключаться некуда.
 *
 * Возвращает FL_ERR_TRANSPORT, если адрес недоступен.
 */
fl_status fl_transport_connect(uint64_t handle,
                               const uint8_t *ip4, uint16_t port,
                               uint64_t *out_conn);

/*
 * Отправляет готовый кадр в соединение.
 *
 * На входе — ЦЕЛЫЙ кадр из fl_frame_encode, а не тело: тип сообщения
 * объявляется один раз, в своём заголовке. Кладёт кадр в очередь и уходит;
 * доставка гарантируется, порядок — тоже, а вот факт доставки клиент узнаёт по
 * событию FL_EV_FRAME.
 *
 * До завершения рукопожатия возвращает FL_ERR_INVALID_ARG: шифровать нечем.
 * При закрытом соединении возвращает FL_ERR_TRANSPORT, при ошибке шифрования —
 * FL_ERR_CRYPTO.
 */
fl_status fl_transport_send(uint64_t handle, uint64_t conn,
                            const uint8_t *frame, size_t frame_len);

/* Состояния соединения, возвращаемые fl_transport_conn_state. */
#define FL_CONN_UNKNOWN       0u /* соединения нет или оно уже удалено */
#define FL_CONN_HANDSHAKING   1u /* идёт рукопожатие Noise XX */
#define FL_CONN_READY         2u /* рукопожатие завершено, соединение готово */
#define FL_CONN_CLOSED        3u /* соединение закрыто/оборвано */
#define FL_CONN_NO_TRANSPORT  4u /* транспорт по этому handle не запущен/освобождён */

/* Возвращает состояние конкретного соединения conn внутри транспорта handle. */
uint32_t fl_transport_conn_state(uint64_t handle, uint64_t conn);

/* Копирует 32-байтный статический публичный ключ удалённой стороны после
 * завершения Noise XX. Требует out_cap >= 32. Если рукопожатие не завершено
 * или соединение закрыто, возвращает FL_ERR_TRANSPORT или FL_ERR_INVALID_ARG. */
fl_status fl_transport_conn_remote_static(uint64_t handle, uint64_t conn,
                                          uint8_t *out_key, size_t out_cap);

/* Возвращает объём неотправленных данных в очереди соединения (в байтах). */
fl_status fl_transport_outbox_len(uint64_t handle, uint64_t conn, size_t *out_len);

/* Закрывает соединение, оставляя транспорт работать. */
fl_status fl_transport_conn_close(uint64_t handle, uint64_t conn);

/*
 * Порт, на котором транспорт принимает соединения.
 *
 * Ноль означает «транспорта нет»: клиенту это нужно отличать от порта, и
 * показывать «0» в настройках было бы враньём.
 */
uint16_t fl_transport_port(uint64_t handle);

/* Останавливает транспорт: сокеты закрыты, состояние сброшено. */
fl_status fl_transport_stop(uint64_t handle);

/*
 * Освобождает транспорт.
 *
 * Повторный вызов с тем же хэндлом даёт FL_ERR_INVALID_ARG, а не паникует:
 * клиент вправе освободить объект в обработчике ошибки, не зная, что он уже
 * освобождён.
 */
fl_status fl_transport_free(uint64_t handle);

/*
 * Размер fl_trans_event в этой сборке.
 *
 * Клиент сверяет это число со своим, чтобы замететь расхождение версий
 * заголовка: иначе он записывал бы события мимо своего буфера.
 */
size_t fl_transport_event_size(void);

/* Освобождает буфер, выделенный ядром. Вызывается ровно один раз. */
void fl_free(uint8_t *ptr, size_t len);

/* Версия ABI этой сборки библиотеки. */
uint32_t fl_abi_version(void);

#ifdef __cplusplus
}
#endif

#endif /* BRAIDWORK_CORE_H */
