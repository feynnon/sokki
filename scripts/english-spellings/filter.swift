import AppKit
let c = NSSpellChecker.shared
func k(_ w: String, _ l: String) -> Bool { c.checkSpelling(of: w, startingAt: 0, language: l, wrap: false, inSpellDocumentWithTag: 0, wordCount: nil).length == 0 }
var keep = 0, drop = [String: Int]()
while let line = readLine() {
  let p = line.split(separator: "\t").map(String.init); if p.count != 2 { continue }
  let (us, gb) = (p[0], p[1])
  var why = ""
  if !k(us,"en") { why = "us-unknown" } else if k(us,"en_GB") { why = "us-also-gb" }
  else if !k(gb,"en_GB") { why = "gb-unknown" } else if k(gb,"en") { why = "gb-also-us" }
  else if [us, gb, us.capitalized, gb.capitalized].contains(where: { k($0, "de") }) { why = "german" }  // "Organisation" is German
  if why.isEmpty { print("\(us)\t\(gb)"); keep += 1 } else { drop[why, default: 0] += 1 }
}
FileHandle.standardError.write("keep \(keep) drop \(drop)\n".data(using: .utf8)!)
