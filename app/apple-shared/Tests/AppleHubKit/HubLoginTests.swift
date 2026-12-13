import Testing
@testable import AppleHubKit

@Test func passwordOnlyFillKeepsCurrentUser() {
    var form = HubLogin()
    #expect(form.username == "admin")
    #expect(!form.isComplete)
    let passwordOnly = form.fill(username: "", password: " 0✓ ")
    #expect(passwordOnly)
    #expect(form.isComplete)
    #expect(form.username == "admin")
    #expect(form.password == " 0✓ ")
    form.username = "guest"
    let next = form.fill(username: "", password: "another")
    #expect(next)
    #expect(form.username == "guest")
}

@Test func selectingAnotherAccountReplacesBothFields() {
    var form = HubLogin()
    form.password = "previous"
    let switched = form.fill(username: "operator", password: "replacement")
    #expect(switched)
    #expect(form.username == "operator")
    #expect(form.password == "replacement")
    let empty = form.fill(username: "admin", password: "")
    #expect(!empty)
    #expect(form.username == "operator")
    #expect(form.password == "replacement")
    form = HubLogin()
    #expect(form.username == "admin")
    #expect(form.password.isEmpty)
}
