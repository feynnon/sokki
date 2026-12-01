import AppKit
let c = NSSpellChecker.shared
func k(_ w: String, _ l: String) -> Bool { c.checkSpelling(of: w, startingAt: 0, language: l, wrap: false, inSpellDocumentWithTag: 0, wordCount: nil).length == 0 }
func g(_ w: String, _ l: String) -> [String] { c.guesses(forWordRange: NSRange(location: 0, length: (w as NSString).length), in: w, language: l, inSpellDocumentWithTag: 0) ?? [] }
while let w = readLine() {
  if w.isEmpty { continue }
  let de = k(w,"de"), en = k(w,"en"), gb = k(w,"en_GB")
  var gs: [String] = []
  if !(de || en || gb) { gs = Array((g(w,"de") + g(w,"en")).prefix(8)) }
  print([w, de ? "1":"0", en ? "1":"0", gb ? "1":"0", gs.joined(separator: "|")].joined(separator: "\t"))
}
