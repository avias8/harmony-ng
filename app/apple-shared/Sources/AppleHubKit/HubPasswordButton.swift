#if !os(watchOS)
import AuthenticationServices
import SwiftUI
#endif

/// A Passwords entry can be saved for this URL. Apple matches the host via
/// webcredentials. Nothing in the authentication flow loads this page.
public let hubPasswordSite = "https://harmony-ng.downwithmusk.ca/"

/// Kept in the login form only. A password-only fill preserves the editable account.
public struct HubLogin {
    public var username = "admin"
    public var password = ""
    public init() {}
    public var isComplete: Bool { !username.isEmpty && !password.isEmpty }

    @discardableResult
    public mutating func fill(username: String, password: String) -> Bool {
        guard !password.isEmpty else { return false }
        if !username.isEmpty { self.username = username }
        self.password = password
        return true
    }
}

#if !os(watchOS)
/// A user-initiated alternative to the native keyboard's AutoFill menu. On tvOS
/// Authentication Services presents the nearby-device sign-in sheet. Selecting
/// a credential fills the form, leaving the destination and remember choice visible.
public struct HubPasswordButton: View {
    @StateObject private var request = PasswordRequest()
    @Binding private var login: HubLogin
    private let origin: String
    private let onFill: () -> Void
    private let onFailure: (String) -> Void

    public init(origin: String, login: Binding<HubLogin>, onFill: @escaping () -> Void = {},
                onFailure: @escaping (String) -> Void) {
        self.origin = origin
        _login = login
        self.onFill = onFill
        self.onFailure = onFailure
    }

    public var body: some View {
        Button {
            request.start { result in
                switch result {
                case .success(let credential):
                    if login.fill(username: credential.user, password: credential.password) {
                        onFill()
                    } else {
                        onFailure(PasswordRequest.help)
                    }
                case .failure:
                    onFailure(PasswordRequest.help)
                }
            }
        } label: {
            #if os(tvOS)
            Label("AutoFill with iPhone", systemImage: "iphone")
            #else
            Label("AutoFill", systemImage: "key.fill")
            #endif
        }
        .disabled(request.pending)
        .background(WindowReader(request: request))
        .onChange(of: origin) { _, _ in request.stop() }
        .onDisappear { request.stop() }
    }
}

@MainActor
private final class PasswordRequest: NSObject, ObservableObject, ASAuthorizationControllerDelegate {
    static let help = "Save your Hub login in your password manager for \(hubPasswordSite) or enter it in the Password field."
    #if os(macOS)
    weak var view: NSView?
    #else
    weak var view: UIView?
    #endif
    @Published private(set) var pending = false
    private var controller: ASAuthorizationController?
    private var completion: ((Result<ASPasswordCredential, Error>) -> Void)?

    func start(_ completion: @escaping (Result<ASPasswordCredential, Error>) -> Void) {
        guard controller == nil else { return }
        guard let window = view?.window else { return completion(.failure(HubError.invalidResponse)) }
        let next = ASAuthorizationController(authorizationRequests: [ASAuthorizationPasswordProvider().createRequest()])
        self.completion = completion
        controller = next
        presenter = Presenter(window)
        pending = true
        next.delegate = self
        next.presentationContextProvider = presenter
        next.performRequests()
    }

    // A request belongs to this form's window, even when other windows are open.
    private var presenter: Presenter?
    @MainActor
    private final class Presenter: NSObject, ASAuthorizationControllerPresentationContextProviding {
        let window: ASPresentationAnchor
        init(_ window: ASPresentationAnchor) { self.window = window }
        func presentationAnchor(for controller: ASAuthorizationController) -> ASPresentationAnchor { window }
    }

    func stop() {
        let old = controller
        reset()
        if #available(tvOS 18, *) { old?.cancel() }
    }

    private func reset() {
        controller?.delegate = nil
        controller?.presentationContextProvider = nil
        controller = nil
        presenter = nil
        completion = nil
        pending = false
    }

    func authorizationController(controller: ASAuthorizationController, didCompleteWithAuthorization result: ASAuthorization) {
        guard controller === self.controller else { return }
        let callback = completion
        reset()
        if let credential = result.credential as? ASPasswordCredential {
            callback?(.success(credential))
        } else {
            callback?(.failure(HubError.invalidResponse))
        }
    }

    func authorizationController(controller: ASAuthorizationController, didCompleteWithError error: Error) {
        guard controller === self.controller else { return }
        let callback = completion
        reset()
        if (error as? ASAuthorizationError)?.code != .canceled { callback?(.failure(error)) }
    }
}

#if os(macOS)
private struct WindowReader: NSViewRepresentable {
    let request: PasswordRequest
    func makeNSView(context: Context) -> NSView { NSView() }
    func updateNSView(_ view: NSView, context: Context) { request.view = view }
}
#else
private struct WindowReader: UIViewRepresentable {
    let request: PasswordRequest
    func makeUIView(context: Context) -> UIView { UIView() }
    func updateUIView(_ view: UIView, context: Context) { request.view = view }
}
#endif
#endif
