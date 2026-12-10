#include <windows.h>
#include <wchar.h>

#define CAPACITY 32768

static int launch_error(const wchar_t *message) {
    MessageBoxW(NULL, message, L"ChessVision", MB_OK | MB_ICONERROR);
    return 1;
}

int WINAPI wWinMain(HINSTANCE instance, HINSTANCE previous, LPWSTR arguments, int show) {
    (void)instance;
    (void)previous;
    (void)arguments;
    (void)show;
    static wchar_t directory[CAPACITY], python[CAPACITY], command[CAPACITY];
    DWORD length = GetModuleFileNameW(NULL, directory, CAPACITY);
    if (!length || length >= CAPACITY)
        return launch_error(L"Move the ChessVision folder to a shorter path.");
    wchar_t *last_slash = wcsrchr(directory, L'\\');
    if (!last_slash)
        return launch_error(L"ChessVision could not locate its app folder.");
    *last_slash = L'\0';
    if (swprintf(python, CAPACITY, L"%ls\\runtime\\pythonw.exe", directory) < 0 ||
        swprintf(command, CAPACITY, L"\"%ls\" -B \"%ls\\launch.pyw\"", python, directory) < 0)
        return launch_error(L"Move the ChessVision folder to a shorter path.");

    STARTUPINFOW startup = {0};
    PROCESS_INFORMATION child = {0};
    startup.cb = sizeof(startup);
    if (!CreateProcessW(python, command, NULL, NULL, FALSE, 0, NULL, directory, &startup, &child))
        return launch_error(L"Extract the whole ChessVision ZIP and open ChessVision.exe from the extracted folder.");
    CloseHandle(child.hThread);
    CloseHandle(child.hProcess);
    return 0;
}
