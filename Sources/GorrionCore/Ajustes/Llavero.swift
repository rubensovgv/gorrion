import Foundation
import Security

enum Key {
  static func query(_ provider: APIProvider) -> [String: Any] {
    [
      kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: "com.sovgv.gorrion",
      kSecAttrAccount as String: provider.name,
    ]
  }
  static func read(_ provider: APIProvider) -> String? {
    var q = query(provider)
    q[kSecReturnData as String] = true
    var value: CFTypeRef?
    guard SecItemCopyMatching(q as CFDictionary, &value) == errSecSuccess, let d = value as? Data
    else { return nil }
    return String(data: d, encoding: .utf8)
  }
  static func save(_ key: String?, for provider: APIProvider) throws {
    let q = query(provider) as CFDictionary
    if let key {
      let changes = [kSecValueData as String: Data(key.utf8)]
      let status = SecItemUpdate(q, changes as CFDictionary)
      if status == errSecItemNotFound {
        if SecItemAdd(query(provider).merging(changes) { a, _ in a } as CFDictionary, nil)
          == errSecSuccess
        {
          return
        }
      } else if status == errSecSuccess {
        return
      }
    } else if [errSecSuccess, errSecItemNotFound].contains(SecItemDelete(q)) {
      return
    }
    throw Failure(t("No se pudo acceder al Llavero", "Could not access Keychain"))
  }
}
