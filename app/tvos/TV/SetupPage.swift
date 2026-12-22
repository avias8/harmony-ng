import SwiftUI
import AppleHubKit

struct SetupPage<Content: View>: View {
    let title: String
    let context: String
    var close = "Done"
    @ViewBuilder var content: () -> Content
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(alignment: .leading, spacing: 30) {
            HStack {
                VStack(alignment: .leading, spacing: 6) {
                    Text(context).font(.system(size: 28, weight: .semibold)).foregroundStyle(Look.quiet).lineLimit(1)
                    Text(title).font(.system(size: 56, weight: .bold)).tracking(-0.8)
                }
                Spacer()
                Button(close) { dismiss() }.buttonStyle(ActionButton())
            }.padding(.horizontal, 30).focusSection()
            ScrollView {
                VStack(alignment: .leading, spacing: 18) { content() }
                    .font(.system(size: 29)).padding(30)
            }.scrollIndicators(.hidden).focusSection()
        }
        .padding(.horizontal, -30)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Backdrop(dim: 0.22))
        .onExitCommand { dismiss() }
    }
}

struct NumberRow: View {
    let title: String
    @Binding var value: Int
    let range: ClosedRange<Int>
    let increment: Int
    var body: some View {
        HStack(spacing: 18) {
            Text(title).font(.system(size: 31, weight: .medium))
            Spacer()
            adjust(-10)
            adjust(-1)
            Text("\(value)" + (increment == 1 ? "" : " ms")).font(.system(size: 34, weight: .semibold)).monospacedDigit()
                .contentTransition(.numericText()).animation(.snappy, value: value).frame(width: 226)
            adjust(1)
            adjust(10)
        }.padding(.leading, 30).padding(.trailing, 18).frame(height: 104).panel(radius: Look.row).focusSection()
    }
    private func adjust(_ scale: Int) -> some View {
        let amount = increment * scale
        let next = min(range.upperBound, max(range.lowerBound, value + amount))
        return Button((amount > 0 ? "+" : "−") + String(abs(amount))) { value = next }
            .buttonStyle(ActionButton()).disabled(next == value)
    }
}
