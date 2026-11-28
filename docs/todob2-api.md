# To Do web backend (`todob2`)

Captured 2026-11-27 from `to-do.office.com` (work account) by recording the official web app over CDP.
Not a public API: Microsoft can change it without notice.

Base: `https://substrate.office.com/todob2/api/v1`

## Auth and headers
- `Authorization: Bearer <token>`: `aud=https://outlook.office.com`, `appid=3ff8e6ba-7dc3-4e9e-ba40-ee12b60d6d48` ("Microsoft Todo web app"), lifetime 80 min. Issued to the web app by MSAL in the browser (SPA client: refresh token bound to the `to-do.office.com` origin, max 24 h).
- `Origin: https://to-do.office.com`
- `X-AnchorMailbox: <UPN or id>`
- `x-scenariotag: ToDo-Web`, `X-Todo-Request-Id: <uuid per request>`
- `X-PlannerEnabled: True`, `X-FlaggedListEnabled: True`, `X-CrossTenantSupported: True`, `X-TeamsFLWTaskSupported: True`
- `Prefer: outlook.body-content-type="HTML", odata.maxpagesize=50, odata.track-changes`
- Web app adds `$select=*,AllExtensions/com_microsoft_uno_richplannertask` on task calls and `$select=*,AllExtensions/Com_Wunderlist_Import,AllExtensions/com_microsoft_uno` on folder calls.

## Read
| Call | Notes |
|---|---|
| `GET /taskfolders?maxPageSize=50[&deltatoken=]` | Lists. `{Value:[...], DeltaLink}` |
| `GET /taskfolders/{folderId}/tasks?$expand=LinkedEntity&maxpagesize=50[&deltatoken=&parentFolderId=]` | Tasks of a list, delta-able |
| `GET /taskfolders/PlannerTaskList/tasks` | Planner "Assigned to me" |
| `GET /foldergroups?maxPageSize=` | List groups, delta-able |
| `GET /myDayFeed/sections/suggestedTasks` | My Day suggestions |
| `GET /settings`, `GET /mastercategories`, `GET /capabilities` | `{Value:[{Key,Value}]}` / categories / feature flags |
| `GET /realtime` | `text/event-stream`, events `{Type:"KeepAlive"}`, `{Id, RequestId, Operation:"Updated", Payload, Type:"Setting"}`, and `Type:"Task"` with `Operation` `Created`/`Updated` (smoke run 2026-11-27) |

Delta: response carries `DeltaLink`; call it again to get only changes.

Folders returned by `GET /taskfolders`: the default list (`IsDefaultFolder:true`, "Tasks"), custom lists (`FolderType:null`, e.g. a user's own list), `FolderType:"com.microsoft.outlook.email.flagged"` (Flagged email) and `Id:"PlannerTaskList"`, `FolderType:"com.microsoft.planner"` (Assigned to me). My Day, Important and Planned are not folders: the client derives them from `CommittedDay`, `Importance` and `DueDateTime`.

Paging: a custom list with 69 tasks came back as 50 + 19 over two calls (completed tasks included), so follow the link until the last page.

## Write (all observed, status in brackets)
| Action | Call | Body |
|---|---|---|
| Create list | `POST /taskfolders` (201) | `{"Name","OrderDateTime","ShowCompletedTasks":true,"ThemeColor":"blue"}` |
| Rename list | `PATCH /taskfolders/{folderId}` (200) | `{"Name"}` |
| Delete list | `DELETE /taskfolders/{folderId}` (204) | |
| Create task | `POST /taskfolders/{folderId}/tasks` (201) | `{"ParentFolderId","CreatedWithLocalId":"web:<uuid>:l-<rand>","Subject","OrderDateTime","Importance":"Normal"}` |
| Rename task | `PATCH /taskfolders/{folderId}/tasks/{taskId}` (200) | `{"Subject"}` |
| Add to My Day | same PATCH | `{"ParentFolderId","CommittedDay":"YYYY-MM-DD","CommittedOrder":"<ISO>"}` |
| Note | same PATCH | `{"Body":{"Content":"<div>..</div>","ContentType":"HTML"},"BodyLastModifiedTime"}` |
| Due date | same PATCH | `{"DueDateTime":{"DateTime":"YYYY-MM-DD","TimeZone":"Asia/Jakarta"}}` |
| Reminder | same PATCH | `{"IsReminderOn":true,"ReminderDateTime":{"DateTime":"<ISO UTC>","TimeZone":"UTC"}}` |
| Repeat | same PATCH | `{"Recurrence":{"FirstDayOfWeek":"Sunday","RecurrenceType":"Weekly"},"DueDateTime":{..}}` (Daily, Weekdays, Weekly, Monthly, Yearly, Custom in UI) |
| Important | same PATCH | `{"Importance":"High","OrderDateTime","CommittedOrder"}` |
| Complete | same PATCH | `{"Status":"Completed","CompletedDateTime":{"DateTime":"YYYY-MM-DD HH:MM:SS","TimeZone":"Asia/Jakarta"},"IsReminderOn":false}`. For a repeating task the response is the same id, still `NotStarted`, due moved to the next occurrence; the server adds a separate completed copy with a new id (seen in the following delta) |
| Delete task | `DELETE /tasks/{taskId}` (204) | |
| Add step | `POST /tasks/{taskId}/subtasks` (201) | `{"Subject","OrderDateTime"}` |
| Complete step | `PATCH /tasks/{taskId}/subtasks/{stepGuid}` (200) | `{"IsCompleted":true}` |
| Setting | `PATCH /settings/{Key}` (200/201) | `{"Key","Value"}` |

## Not captured, guessed, confirmed live by `just smoke` (2026-11-27)
Same PATCH endpoint, nulling what the captured call sets (`mstodo_api::patch`):
| Action | Body |
|---|---|
| Reopen task | `{"Status":"NotStarted","CompletedDateTime":null}` |
| Remove from My Day | `{"CommittedDay":null,"CommittedOrder":null}` |
| Clear due date | `{"DueDateTime":null}` |
| Reminder off | `{"IsReminderOn":false}` (also part of the captured "complete" body) |
| Never repeat | `{"Recurrence":null}` |
| Uncheck step | `PATCH /tasks/{taskId}/subtasks/{stepGuid}` `{"IsCompleted":false}` |

## Task fields (response)
`Id, ParentFolderId, Subject, Status (NotStarted|Completed), Importance (Normal|High), Body{Content,ContentType}, DueDateTime{DateTime,TimeZone}, ReminderDateTime, IsReminderOn, Reminder{ReminderType,SnoozeTimeInMinutes,IsSnoozed,...}, Recurrence, CommittedDay, CommittedOrder (My Day), CompletedDateTime, CreatedDateTime, LastModifiedDateTime, OrderDateTime, Categories[], Subtasks[{Id,Subject,IsCompleted,OrderDateTime,CompletedDateTime}], LinkedEntities[], ChangeKey, CreatedWithLocalId, Sensitivity`

## Not yet captured
Attachments (`Add file`), categories, list groups write, sharing, move task between lists. `/realtime` does send task events (`Task/Created`, `Task/Updated`), shape of their payload not recorded.
