package io.github.quentingimenez.schuss

import org.w3c.dom.Document
import org.w3c.dom.Element
import java.io.File
import javax.xml.parsers.DocumentBuilderFactory

/** The namespace of the attributes of Android in a manifest or a resource. */
const val ANDROID = "http://schemas.android.com/apk/res/android"

/** The file or the directory that the build of the app gives its JVM tests as [property]. */
fun built(property: String): File =
    File(
        System.getProperty(property)
            ?: throw IllegalStateException("the build gives the JVM tests no $property"),
    )

/** The XML document of [file], with its namespaces. */
fun xml(file: File): Document {
    val factory = DocumentBuilderFactory.newInstance()
    factory.isNamespaceAware = true
    return factory.newDocumentBuilder().parse(file)
}

/** The elements of [document] named [tag], in order. */
fun elements(
    document: Document,
    tag: String,
): List<Element> {
    val nodes = document.getElementsByTagName(tag)
    return (0 until nodes.length).map { nodes.item(it) as Element }
}
