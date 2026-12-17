package io.github.quentingimenez.schuss

import org.junit.Assert.assertEquals
import org.junit.Test
import org.w3c.dom.Document
import org.w3c.dom.Element
import java.io.File

/**
 * Nothing leaves the phone: the traces of a day are personal data. The merged manifest of the app
 * allows no backup, and its rules exclude every domain of its files, those of the storage
 * protected by the device included, from the backup and from the transfer to a new phone.
 */
class BackupTest {
    private val domains =
        setOf(
            "root",
            "file",
            "database",
            "sharedpref",
            "external",
            "device_root",
            "device_file",
            "device_database",
            "device_sharedpref",
        )

    private val application: Element by lazy {
        elements(xml(built("schuss.manifest")), "application").single()
    }

    /** The rules the attribute [name] of the application names, `@xml/<file>`. */
    private fun rules(name: String): Document {
        val reference = application.getAttributeNS(ANDROID, name)
        val file = reference.removePrefix("@xml/")
        assertEquals("$name names a resource of res/xml", "@xml/$file", reference)
        return xml(File(built("schuss.resources"), "xml/$file.xml"))
    }

    /** The domains [section] excludes with the path `.`, after checking it includes nothing. */
    private fun excluded(section: Element): Set<String> {
        val includes = section.getElementsByTagName("include").length
        assertEquals("an include in ${section.tagName}", 0, includes)
        val excludes = section.getElementsByTagName("exclude")
        val found = HashSet<String>()
        for (index in 0 until excludes.length) {
            val exclude = excludes.item(index) as Element
            val domain = exclude.getAttribute("domain")
            assertEquals("the path of $domain", ".", exclude.getAttribute("path"))
            found.add(domain)
        }
        return found
    }

    @Test
    fun theMergedManifestAllowsNoBackup() {
        assertEquals("false", application.getAttributeNS(ANDROID, "allowBackup"))
    }

    @Test
    fun fromAndroid12NoDomainGoesToTheCloudOrToANewPhone() {
        val rules = rules("dataExtractionRules")
        for (section in listOf("cloud-backup", "device-transfer")) {
            assertEquals(section, domains, excluded(elements(rules, section).single()))
        }
        assertEquals(0, rules.getElementsByTagName("include").length)
    }

    @Test
    fun upToAndroid11NoDomainGoesToTheBackup() {
        val rules = rules("fullBackupContent")
        assertEquals("full-backup-content", rules.documentElement.tagName)
        assertEquals(domains, excluded(rules.documentElement))
    }
}
